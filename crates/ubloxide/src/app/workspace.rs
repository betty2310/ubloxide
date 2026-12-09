//! The root view, laid out as in Zed: the title bar with the receiver
//! picker and the actions for all receivers, the sidebar of everything the
//! receiver on screen can show, its tabs and the panel of the selected tab,
//! and the status bar.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gnss_link::session::{self, Session};
use gnss_link::source::{self, serial};
use gnss_link::{ReceiverConfig, SourceSpec};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::message_setup::ReceiverSetup;
use super::overview::{self, Summary};
use super::receiver::Receiver;
use super::recording::{self, ToggleRecording};
use super::tab::ReceiverTab;
use super::{empty_state, sidebar, status_bar};
use crate::cli::Options;
use crate::harness::Bench;
use crate::panels::PanelId;
use crate::settings::{FontChoice, Settings, ThemeChoice};
use crate::theme::{self, palette};

/// USB ignores the baud rate. The connect slice finds it for a UART.
const DEFAULT_BAUD: u32 = 115_200;
const APP_ICON: &[u8] = include_bytes!("../../assets/app-icon-64.png");

pub struct Workspace {
    tabs: Vec<Entity<ReceiverTab>>,
    active: usize,
    first_panel: PanelId,
    record_root: PathBuf,
    sidebar_open: bool,
    /// What the newest action for all receivers did, such as \"No u-blox
    /// receiver found.\"
    notice: Option<SharedString>,
    bench: Option<Bench>,
    icon: Arc<Image>,
    /// Redraw the title bar, the sidebar, and the status bar when a
    /// receiver has news or a tab opens a panel. One pair for each tab.
    _redraw: Vec<[Subscription; 2]>,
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
            tabs: Vec::new(),
            active: 0,
            first_panel: options.panel.clone().unwrap_or(PanelId::Pvt),
            record_root: options
                .record_dir
                .clone()
                .unwrap_or_else(session::default_root),
            sidebar_open: true,
            notice: None,
            bench: None,
            icon: Arc::new(Image::from_bytes(ImageFormat::Png, APP_ICON.to_vec())),
            _redraw: Vec::new(),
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
                .map(|session| session.file_for(this.tabs.len() + 1, &source.label()));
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

    fn add(&mut self, config: ReceiverConfig, cx: &mut Context<Self>) {
        let receiver = cx.new(|cx| Receiver::new(config, cx));
        let first_panel = self.first_panel.clone();
        let tab = cx.new(|cx| ReceiverTab::new(receiver.clone(), first_panel, cx));
        self._redraw.push([
            cx.observe(&receiver, |_, _, cx| cx.notify()),
            cx.observe(&tab, |_, _, cx| cx.notify()),
        ]);
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
        cx.notify();
    }

    pub fn receivers(&self, cx: &App) -> Vec<Entity<Receiver>> {
        self.tabs
            .iter()
            .map(|tab| tab.read(cx).receiver().clone())
            .collect()
    }

    fn active_receiver(&self, cx: &App) -> Option<Entity<Receiver>> {
        Some(self.tabs.get(self.active)?.read(cx).receiver().clone())
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.tabs.len() {
            self.active = ix;
            cx.notify();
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

    /// Opens every u-blox USB receiver that is not open yet.
    fn connect_receivers(&mut self, cx: &mut Context<Self>) {
        let open: Vec<SourceSpec> = self
            .receivers(cx)
            .iter()
            .map(|receiver| receiver.read(cx).source().clone())
            .collect();
        let found = match serial::list_ports() {
            Ok(ports) => ports,
            Err(error) => {
                self.notice = Some(format!("Cannot list the serial ports: {error}").into());
                return cx.notify();
            }
        };
        let new: Vec<SourceSpec> = found
            .into_iter()
            .filter(|port| port.is_ublox)
            .map(|port| SourceSpec::Serial {
                port: port.name,
                baud: DEFAULT_BAUD,
            })
            .filter(|source| !open.contains(source))
            .collect();
        self.notice = new
            .is_empty()
            .then(|| "No new u-blox USB receiver found.".into());
        for source in new {
            self.add(ReceiverConfig::new(source), cx);
        }
        cx.notify();
    }

    /// Starts or stops the recording of all live receivers. One session
    /// folder gets one file for each receiver. Each receiver first turns on
    /// all messages and reads its configuration, so that the recorder can
    /// put the configuration at the start of the file.
    fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        let receivers = self.receivers(cx);
        if recording::is_recording(&receivers, cx) {
            recording::stop(&receivers, cx);
            self.notice = None;
            return cx.notify();
        }
        let session = self.new_session();
        let live: Vec<(Entity<ReceiverSetup>, PathBuf)> = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(ix, tab)| {
                let tab = tab.read(cx);
                let receiver = tab.receiver().read(cx);
                receiver.source().is_live().then(|| {
                    let path = session.file_for(ix + 1, &receiver.label());
                    (tab.setup().clone(), path)
                })
            })
            .collect();
        self.notice = Some(if live.is_empty() {
            "No live receiver to record.".into()
        } else {
            format!("Recording to {}", session.dir.display()).into()
        });
        for (setup, path) in live {
            setup.update(cx, |setup, cx| setup.all_messages_on_then_record(path, cx));
        }
        cx.notify();
    }

    fn close_active(&mut self, cx: &mut Context<Self>) {
        if self.active < self.tabs.len() {
            // Dropping the tab stops the thread of its receiver.
            self.tabs.remove(self.active);
            drop(self._redraw.remove(self.active));
            self.active = self.active.min(self.tabs.len().saturating_sub(1));
            cx.notify();
        }
    }

    fn active_setup(&self, cx: &App) -> Option<Entity<ReceiverSetup>> {
        Some(self.tabs.get(self.active)?.read(cx).setup().clone())
    }

    /// The button that names the receiver on screen and opens the list of
    /// receivers and the ways to add one.
    fn receiver_picker(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let receivers: Vec<(SharedString, Summary)> = self
            .receivers(cx)
            .iter()
            .map(|receiver| {
                let receiver = receiver.read(cx);
                (receiver.label(), overview::summarize(receiver.snapshot()))
            })
            .collect();
        let active = self.active;
        let active_is_live = self
            .active_receiver(cx)
            .is_some_and(|receiver| receiver.read(cx).source().is_live());
        let has_saved = self
            .active_setup(cx)
            .is_some_and(|setup| setup.read(cx).has_saved());
        let theme = cx.theme();
        let muted = theme.muted_foreground;

        let button = Button::new("receiver-picker").ghost().small();
        let button = match receivers.get(active) {
            Some((label, summary)) => button
                .child(dot(fix_color(summary, cx)))
                .child(label.clone())
                .child(overview::badges(summary, cx)),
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
            for (ix, (label, summary)) in receivers.iter().enumerate() {
                let (label, summary) = (label.clone(), summary.clone());
                let workspace = workspace.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, cx| {
                        h_flex()
                            .gap_2()
                            .child(dot(fix_color(&summary, cx)))
                            .child(label.clone())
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
                .item(
                    PopupMenuItem::new("Connect USB receivers")
                        .on_click(act(Self::connect_receivers)),
                )
                .item(PopupMenuItem::new("Open .ubx file…").on_click(act(Self::open_files)));
            if active_is_live {
                let workspace = workspace.clone();
                let run = move |run: fn(&ReceiverSetup, &App)| {
                    let workspace = workspace.clone();
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                        let setup = workspace
                            .upgrade()
                            .and_then(|workspace| workspace.read(cx).active_setup(cx));
                        if let Some(setup) = setup {
                            run(setup.read(cx), cx);
                        }
                    }
                };
                let messages = if has_saved {
                    PopupMenuItem::new("Restore messages").on_click(run(ReceiverSetup::restore))
                } else {
                    PopupMenuItem::new("Turn on all messages")
                        .on_click(run(ReceiverSetup::all_messages_on))
                };
                menu = menu
                    .separator()
                    .item(PopupMenuItem::new("Identify").on_click(run(ReceiverSetup::identify)))
                    .item(messages);
            }
            if !receivers.is_empty() {
                menu = menu.separator().item(
                    PopupMenuItem::new("Close this receiver").on_click(act(Self::close_active)),
                );
            }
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
        let recording = recording::is_recording(&self.receivers(cx), cx);
        let record = Button::new("record")
            .small()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_recording(cx)));
        let record = if recording {
            record.danger().label("Stop recording")
        } else {
            record
                .outline()
                .child(dot(cx.theme().danger))
                .child("Record")
        };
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
                .children(
                    self.notice
                        .clone()
                        .map(|notice| div().text_xs().text_color(muted).truncate().child(notice)),
                )
                .child(div().flex_1())
                .child(
                    Button::new("open")
                        .small()
                        .outline()
                        .label("Open file")
                        .on_click(cx.listener(|this, _, _, cx| this.open_files(cx))),
                )
                .child(record)
                .child(settings_menu()),
        );

        let active = self.tabs.get(self.active).cloned();
        let body = match &active {
            Some(tab) => h_flex()
                .flex_1()
                .min_h_0()
                .when(self.sidebar_open, |row| row.child(sidebar::render(tab, cx)))
                .child(div().flex_1().min_w_0().h_full().child(tab.clone())),
            None => {
                let actions = h_flex()
                    .gap_2()
                    .child(
                        Button::new("connect")
                            .primary()
                            .label("Connect receiver")
                            .on_click(cx.listener(|this, _, _, cx| this.connect_receivers(cx))),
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
            .receivers(cx)
            .into_iter()
            .enumerate()
            .filter(|(ix, _)| *ix != self.active)
            .map(|(_, receiver)| receiver)
            .collect();
        let status = status_bar::render(active.as_ref(), &others, self.sidebar_open, cx);

        v_flex()
            .size_full()
            .on_action(cx.listener(|this, _: &ToggleRecording, _, cx| this.toggle_recording(cx)))
            .bg(background)
            .text_color(foreground)
            .font_family(font)
            .child(title_bar)
            .child(body)
            .child(status)
    }
}
