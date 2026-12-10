//! The root view, laid out as in Zed: the title bar with the receiver
//! picker and the actions for all receivers, the sidebar with a section for
//! each receiver, the tabs of all receivers and the panel of the selected
//! tab, and the status bar.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use gnss_link::session::{self, Session};
use gnss_link::source;
use gnss_link::{ReceiverConfig, RecordingStatus, SourceSpec};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, TitleBar, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::connect;
use super::message_setup::{AllMessagesOn, IdentifyReceiver, ReceiverSetup, RestoreMessages};
use super::overview::{self, Summary};
use super::receiver::Receiver;
use super::recording::{self, ToggleRecording};
use super::tab::{self, OpenReceiver, OpenTab};
use super::{empty_state, sidebar, status_bar};
use crate::cli::Options;
use crate::harness::Bench;
use crate::panels::PanelId;
use crate::settings::{FontChoice, Settings, ThemeChoice};
use crate::theme::{self, palette};
use crate::widgets::format::byte_count;
use crate::widgets::layout::chip;

const APP_ICON: &[u8] = include_bytes!("../../assets/app-icon-64.png");

pub struct Workspace {
    open: Vec<OpenReceiver>,
    /// The receiver on screen: the one of the selected tab, or the newest
    /// one that the user picked.
    active: usize,
    /// The tabs of all receivers, in the order of the tab bar.
    tabs: Vec<OpenTab>,
    active_tab: Option<usize>,
    /// The color of the next receiver that opens.
    next_color: usize,
    first_panel: PanelId,
    record_root: PathBuf,
    sidebar_open: bool,
    /// What the newest action for all receivers did, such as \"No u-blox
    /// receiver found.\"
    notice: Option<SharedString>,
    /// When the app first saw a receiver record, for the time in the
    /// recording strip of the title bar.
    recording_since: Option<Instant>,
    bench: Option<Bench>,
    icon: Arc<Image>,
    _appearance: Subscription,
}

impl Workspace {
    pub fn new(
        options: Options,
        process_start: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            open: Vec::new(),
            active: 0,
            tabs: Vec::new(),
            active_tab: None,
            next_color: 0,
            first_panel: options.panel.clone().unwrap_or(PanelId::Pvt),
            record_root: options
                .record_dir
                .clone()
                .unwrap_or_else(session::default_root),
            sidebar_open: true,
            notice: None,
            recording_since: None,
            bench: None,
            icon: Arc::new(Image::from_bytes(ImageFormat::Png, APP_ICON.to_vec())),
            // Follow the light or dark mode of the system when the settings
            // say so.
            _appearance: cx
                .observe_window_appearance(window, |_, window, cx| theme::apply(Some(window), cx)),
        };
        let session = options.record_dir.is_some().then(|| this.new_session());
        for source in options.sources {
            let record_to = session
                .as_ref()
                .filter(|_| source.is_live())
                .map(|session| session.file_for(this.open.len() + 1, &source.label()));
            this.add(
                ReceiverConfig {
                    record_to,
                    ..ReceiverConfig::new(source)
                },
                cx,
            );
        }
        this.bench = options
            .bench
            .map(|options| Bench::start(options, process_start, cx));
        this
    }

    fn new_session(&self) -> Session {
        Session::new(&self.record_root, source::now())
    }

    /// Opens the receiver in a new sidebar section, with its first panel in
    /// a tab.
    fn add(&mut self, config: ReceiverConfig, cx: &mut Context<Self>) {
        let receiver = cx.new(|cx| Receiver::new(config, cx));
        if receiver.read(cx).source().is_live() {
            connect::identify(receiver.read(cx));
        }
        // Only the newest receiver shows its items, so that the headers of
        // the others stay in sight.
        for open in &mut self.open {
            open.expanded = false;
        }
        self.open
            .push(OpenReceiver::new(receiver.clone(), self.next_color, cx));
        self.next_color += 1;
        self.open_tab(receiver, self.first_panel.clone(), cx);
    }

    pub fn receivers(&self) -> Vec<Entity<Receiver>> {
        self.open
            .iter()
            .map(|open| open.receiver().clone())
            .collect()
    }

    fn position(&self, receiver: &Entity<Receiver>) -> Option<usize> {
        self.open
            .iter()
            .position(|open| open.receiver() == receiver)
    }

    /// The selected tab, if any.
    pub fn active_tab(&self) -> Option<&OpenTab> {
        self.tabs.get(self.active_tab?)
    }

    /// Shows the panel of the receiver, in a new tab when it has none.
    pub fn open_tab(&mut self, receiver: Entity<Receiver>, panel: PanelId, cx: &mut Context<Self>) {
        let tab = OpenTab { receiver, panel };
        let ix = match self.tabs.iter().position(|open| *open == tab) {
            Some(ix) => ix,
            None => {
                self.tabs.push(tab);
                self.tabs.len() - 1
            }
        };
        self.select_tab(ix, cx);
    }

    pub fn select_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        if let Some(receiver) = self.position(&tab.receiver) {
            self.active = receiver;
        }
        self.active_tab = Some(ix);
        cx.notify();
    }

    pub fn close_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        let tab = self.tabs.remove(ix);
        if let Some(receiver) = self.position(&tab.receiver) {
            self.open[receiver].forget(&tab.panel);
        }
        self.active_tab = match self.active_tab {
            _ if self.tabs.is_empty() => None,
            Some(active) if active > ix => Some(active - 1),
            Some(active) => Some(active.min(self.tabs.len() - 1)),
            None => None,
        };
        match self.active_tab {
            Some(active) => self.select_tab(active, cx),
            None => cx.notify(),
        }
    }

    /// Runs a setup action for the receiver on screen.
    fn with_active_setup(&self, run: fn(&ReceiverSetup, &App), cx: &App) {
        if let Some(open) = self.open.get(self.active) {
            run(open.setup().read(cx), cx);
        }
    }

    /// Shows or hides the items of a receiver in the sidebar.
    pub fn toggle_expanded(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(open) = self.open.get_mut(ix) {
            open.expanded = !open.expanded;
            cx.notify();
        }
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }

    /// Shows the receiver: its newest tab, or its first panel in a new tab.
    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(open) = self.open.get(ix) else {
            return;
        };
        let receiver = open.receiver().clone();
        match self.tabs.iter().rposition(|tab| tab.receiver == receiver) {
            Some(tab) => self.select_tab(tab, cx),
            None => self.open_tab(receiver, self.first_panel.clone(), cx),
        }
    }

    fn open_files(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                for path in paths {
                    let source = SourceSpec::File {
                        path,
                        speed: 1.0,
                        looping: false,
                    };
                    this.add(ReceiverConfig::new(source), cx);
                }
            });
        })
        .detach();
    }

    /// Opens the connect dialog. Each receiver it connects gets a sidebar
    /// section and a tab.
    fn open_connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self
            .receivers()
            .iter()
            .map(|receiver| receiver.read(cx).source().clone())
            .collect();
        let workspace = cx.entity().downgrade();
        let on_connect = move |source, cx: &mut App| {
            let _ = workspace.update(cx, |this, cx| this.add(ReceiverConfig::new(source), cx));
        };
        connect::open(open, on_connect, window, cx);
    }

    /// Starts or stops the recording of all live receivers. One session
    /// folder gets one file for each receiver. Each receiver first turns on
    /// all messages and reads its configuration, so that the recorder can
    /// put the configuration at the start of the file.
    fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        let receivers = self.receivers();
        if recording::is_recording(&receivers, cx) {
            recording::stop(&receivers, cx);
            self.notice = None;
            return cx.notify();
        }
        let session = self.new_session();
        let live: Vec<(Entity<ReceiverSetup>, PathBuf)> = self
            .open
            .iter()
            .enumerate()
            .filter_map(|(ix, open)| {
                let receiver = open.receiver().read(cx);
                receiver.source().is_live().then(|| {
                    let path = session.file_for(ix + 1, &receiver.label());
                    (open.setup().clone(), path)
                })
            })
            .collect();
        // The recording strip replaces this notice once the files open.
        self.notice = Some(if live.is_empty() {
            "No live receiver to record.".into()
        } else {
            "Starting the recording…".into()
        });
        for (setup, path) in live {
            setup.update(cx, |setup, cx| setup.all_messages_on_then_record(path, cx));
        }
        cx.notify();
    }

    /// Closes the receiver and its tabs. Dropping the last handle of the
    /// receiver stops its thread.
    pub fn close_receiver(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.open.len() {
            return;
        }
        let receiver = self.open.remove(ix).receiver().clone();
        let selected = self.active_tab().cloned();
        self.tabs.retain(|tab| tab.receiver != receiver);
        self.active_tab = selected
            .and_then(|selected| self.tabs.iter().position(|tab| *tab == selected))
            .or(self.tabs.len().checked_sub(1));
        self.active = self.active.min(self.open.len().saturating_sub(1));
        match self.active_tab {
            Some(active) => self.select_tab(active, cx),
            None => cx.notify(),
        }
    }

    /// The button that names the receiver on screen and opens the list of
    /// receivers and the ways to add one.
    fn receiver_picker(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let receivers: Vec<(SharedString, Option<SharedString>, Summary, bool)> = self
            .receivers()
            .iter()
            .map(|receiver| {
                let receiver = receiver.read(cx);
                let summary = overview::summarize(receiver.snapshot());
                let live = receiver.source().is_live();
                (receiver.label(), connect::identity(receiver), summary, live)
            })
            .collect();
        let active = self.active;
        let color = self.open.get(active).map(|open| open.color(cx));
        let theme = cx.theme();
        let muted = theme.muted_foreground;

        let button = Button::new("receiver-picker").ghost().small();
        let button = match receivers.get(active) {
            Some((label, identity, summary, live)) => {
                // The recording strip next to the picker shows REC.
                let summary = Summary {
                    recording: false,
                    ..summary.clone()
                };
                button
                    .children(color.map(tab::color_mark))
                    .child(dot(fix_color(&summary, cx)))
                    .child(label.clone())
                    .children(identity.clone().map(|identity| device_text(identity, cx)))
                    .child(mode_chip(*live, cx))
                    .child(overview::badges(&summary, cx))
            }
            None => button.child(div().text_color(muted).child("No receiver")),
        };
        let button = button.child(
            gpui_kit::component::Icon::new(IconName::ChevronDown)
                .size_3()
                .text_color(muted),
        );

        let workspace = cx.entity().downgrade();
        button.dropdown_menu(move |menu: PopupMenu, _, _| {
            let act = |run: fn(&mut Workspace, &mut Context<Workspace>)| {
                let workspace = workspace.clone();
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    let _ = workspace.update(cx, run);
                }
            };
            let mut menu = menu.min_w(px(300.)).label("Receivers");
            for (ix, (label, identity, summary, live)) in receivers.iter().enumerate() {
                let (label, identity) = (label.clone(), identity.clone());
                let (summary, live) = (summary.clone(), *live);
                let workspace = workspace.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, cx| {
                        h_flex()
                            .gap_2()
                            .child(dot(fix_color(&summary, cx)))
                            .child(label.clone())
                            .children(identity.clone().map(|identity| device_text(identity, cx)))
                            .child(mode_chip(live, cx))
                            .child(overview::badges(&summary, cx))
                    })
                    .checked(ix == active)
                    .on_click(move |_, _, cx| {
                        let _ = workspace.update(cx, |this, cx| this.select(ix, cx));
                    }),
                );
            }
            if receivers.is_empty() {
                menu = menu.label("None open");
            }
            menu = menu
                .separator()
                .item(PopupMenuItem::new("Connect receiver…").on_click({
                    let workspace = workspace.clone();
                    move |_, window, cx| {
                        let _ = workspace.update(cx, |this, cx| this.open_connect(window, cx));
                    }
                }))
                .item(PopupMenuItem::new("Open .ubx file…").on_click(act(Self::open_files)));
            // The actions of one receiver are in the menu of its sidebar
            // section.
            menu
        })
    }
}

/// The menu of the theme and the font.
fn settings_menu() -> impl IntoElement {
    Button::new("settings")
        .ghost()
        .small()
        .icon(IconName::Settings)
        .tooltip("Theme and font")
        .dropdown_menu_with_anchor(Anchor::TopRight, |menu: PopupMenu, _, cx| {
            let current = *cx.global::<Settings>();
            let mut menu = menu.min_w(px(220.)).label("Theme");
            for choice in ThemeChoice::ALL {
                menu = menu.item(
                    PopupMenuItem::new(choice.label())
                        .checked(current.theme == choice)
                        .on_click(move |_, window, cx| {
                            change_settings(|settings| settings.theme = choice, window, cx)
                        }),
                );
            }
            menu = menu.separator().label("Font");
            for choice in FontChoice::ALL {
                menu = menu.item(
                    PopupMenuItem::new(choice.label())
                        .checked(current.font == choice)
                        .on_click(move |_, window, cx| {
                            change_settings(|settings| settings.font = choice, window, cx)
                        }),
                );
            }
            menu
        })
}

fn change_settings(edit: impl FnOnce(&mut Settings), window: &mut Window, cx: &mut App) {
    let mut settings = *cx.global::<Settings>();
    edit(&mut settings);
    cx.set_global(settings);
    // Without the file the choice holds until the app quits.
    let _ = settings.save();
    theme::apply(Some(window), cx);
}

/// The module and firmware after the name of a receiver, such as "ZED-F9P
/// HPG 1.51". It gives way to the name when space is short.
pub fn device_text(identity: SharedString, cx: &App) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(identity)
}

/// Says whether a receiver is a live port or the replay of a file.
pub fn mode_chip(live: bool, cx: &App) -> Div {
    let theme = cx.theme();
    if live {
        chip("Live", theme.success)
    } else {
        chip("Replay", theme.muted_foreground)
    }
}

/// The file that the receiver on screen records to, or the first other
/// receiver that records, with the time since the recording started and the
/// size of the file. None when no receiver records.
fn recording_strip(
    receivers: &[Entity<Receiver>],
    active: usize,
    root: &Path,
    since: Instant,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let files: Vec<(usize, RecordingStatus)> = receivers
        .iter()
        .enumerate()
        .filter_map(|(ix, receiver)| Some((ix, receiver.read(cx).link().recording.clone()?)))
        .collect();
    let (_, shown) = files
        .iter()
        .find(|(ix, _)| *ix == active)
        .or(files.first())?;
    let path = shown.path.strip_prefix(root).unwrap_or(&shown.path);
    let theme = cx.theme();
    let (red, fg) = (theme.danger, theme.foreground);
    Some(
        h_flex()
            .id("recording-strip")
            .min_w_0()
            .gap_2()
            .px_2()
            .py_0p5()
            .rounded_md()
            .bg(red.opacity(0.14))
            .text_xs()
            .text_color(red)
            .child(dot(red))
            .child(format!("REC {}", clock(since.elapsed().as_secs())))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(fg)
                    .child(path.display().to_string()),
            )
            .child(div().flex_shrink_0().child(byte_count(shown.bytes)))
            .when(files.len() > 1, |strip| {
                strip.child(
                    div()
                        .flex_shrink_0()
                        .child(format!("+{} more", files.len() - 1)),
                )
            })
            .tooltip({
                let full = shown.path.display().to_string();
                move |window, cx| Tooltip::new(full.clone()).build(window, cx)
            }),
    )
}

/// Minutes and seconds, with hours when there are any, such as "02:14" or
/// "1:02:14".
fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

fn fix_color(summary: &Summary, cx: &App) -> Hsla {
    let theme = cx.theme();
    match (&summary.problem, summary.has_fix) {
        (Some(_), _) => theme.danger,
        (None, true) => theme.success,
        (None, false) => theme.muted_foreground,
    }
}

fn dot(color: Hsla) -> Div {
    div().size(px(7.)).flex_shrink_0().rounded_full().bg(color)
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(bench) = &self.bench {
            bench.on_render(window, cx);
        }
        let receivers = self.receivers();
        let recording = recording::is_recording(&receivers, cx);
        match (recording, self.recording_since) {
            (true, None) => {
                self.recording_since = Some(Instant::now());
                self.notice = None;
            }
            (false, Some(_)) => self.recording_since = None,
            _ => {}
        }
        let any_live = receivers
            .iter()
            .any(|receiver| receiver.read(cx).source().is_live());
        let record = Button::new("record")
            .small()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_recording(cx)));
        let record = if recording {
            record.danger().label("Stop")
        } else if any_live {
            record
                .outline()
                .tooltip("Record all live receivers")
                .child(dot(cx.theme().danger))
                .child("Record")
        } else {
            // A replay is not recorded again.
            record
                .outline()
                .disabled(true)
                .tooltip("Connect a receiver to record")
                .label("Record")
        };
        let strip = self.recording_since.and_then(|since| {
            recording_strip(&receivers, self.active, &self.record_root, since, cx)
        });
        let picker = self.receiver_picker(cx);

        let theme = cx.theme();
        let brand = palette(cx).brand;
        let (background, foreground, muted) =
            (theme.background, theme.foreground, theme.muted_foreground);
        let font = theme.font_family.clone();
        let icon = self.icon.clone();
        let title_bar = TitleBar::new().child(
            h_flex()
                .w_full()
                .pr_2()
                .gap_2()
                .child(
                    h_flex()
                        .gap_1p5()
                        .pr_2()
                        .child(img(icon).size(px(18.)))
                        .child(
                            h_flex()
                                .font_weight(FontWeight::BOLD)
                                .text_sm()
                                .child(div().text_color(foreground).child("ubl"))
                                .child(div().text_color(brand).child("oxide")),
                        ),
                )
                .child(picker)
                .children(strip)
                .children(
                    self.notice
                        .clone()
                        .map(|notice| div().text_xs().text_color(muted).truncate().child(notice)),
                )
                .child(div().flex_1())
                .child(
                    // The title bar is a drag area. On Windows a press there
                    // starts the system move loop, which swallows the
                    // release, so a button would never get its click. The
                    // occluding group hides the drag area under the buttons.
                    h_flex()
                        .occlude()
                        .gap_2()
                        .child(
                            Button::new("open")
                                .small()
                                .outline()
                                .label("Open file")
                                .on_click(cx.listener(|this, _, _, cx| this.open_files(cx))),
                        )
                        .child(record)
                        .child(settings_menu()),
                ),
        );

        let body = if self.open.is_empty() {
            None
        } else {
            let sidebar = self
                .sidebar_open
                .then(|| sidebar::render(&self.open, self.active_tab(), cx));
            let main = tab::render(&mut self.open, &self.tabs, self.active_tab, cx);
            Some(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .children(sidebar)
                    .child(div().flex_1().min_w_0().h_full().child(main)),
            )
        };
        let body = match body {
            Some(body) => body,
            None => {
                let actions = h_flex()
                    .gap_2()
                    .child(
                        Button::new("connect")
                            .primary()
                            .label("Connect receiver")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_connect(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("open-empty")
                            .outline()
                            .label("Open file")
                            .on_click(cx.listener(|this, _, _, cx| this.open_files(cx))),
                    );
                div().flex_1().min_h_0().child(empty_state::render(
                    "No receiver yet",
                    "Plug in a ZED-F9P or ZED-F9K by USB, or open a .ubx recording.",
                    actions,
                    cx,
                ))
            }
        };
        let others: Vec<_> = self
            .receivers()
            .into_iter()
            .enumerate()
            .filter(|(ix, _)| *ix != self.active)
            .map(|(_, receiver)| receiver)
            .collect();
        let status = status_bar::render(self.open.get(self.active), &others, self.sidebar_open, cx);

        v_flex()
            .size_full()
            .on_action(cx.listener(|this, _: &ToggleRecording, _, cx| this.toggle_recording(cx)))
            .on_action(cx.listener(|this, _: &IdentifyReceiver, _, cx| {
                this.with_active_setup(ReceiverSetup::identify, cx)
            }))
            .on_action(cx.listener(|this, _: &AllMessagesOn, _, cx| {
                this.with_active_setup(ReceiverSetup::all_messages_on, cx)
            }))
            .on_action(cx.listener(|this, _: &RestoreMessages, _, cx| {
                this.with_active_setup(ReceiverSetup::restore, cx)
            }))
            .bg(background)
            .text_color(foreground)
            .font_family(font)
            .child(title_bar)
            .child(body)
            .child(status)
    }
}
