//! The root view: the bar with the actions for all receivers, one tab for
//! each receiver, and the tab on screen.

use std::path::PathBuf;
use std::time::Instant;

use gnss_link::session::{self, Session};
use gnss_link::source::{self, serial};
use gnss_link::{Command, ReceiverConfig, SourceSpec};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use super::overview;
use super::receiver::Receiver;
use super::tab::ReceiverTab;
use crate::cli::Options;
use crate::harness::Bench;
use crate::panels::PanelId;

/// USB ignores the baud rate. The connect slice finds it for a UART.
const DEFAULT_BAUD: u32 = 115_200;

pub struct Workspace {
    tabs: Vec<Entity<ReceiverTab>>,
    active: usize,
    first_panel: PanelId,
    record_root: PathBuf,
    /// What the newest action for all receivers did, such as "No u-blox
    /// receiver found."
    notice: Option<SharedString>,
    bench: Option<Bench>,
    /// Redraw the bar above the tabs when a receiver has news.
    _redraw: Vec<Subscription>,
}

impl Workspace {
    pub fn new(options: Options, process_start: Instant, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            tabs: Vec::new(),
            active: 0,
            first_panel: options.panel.unwrap_or(PanelId::Pvt),
            record_root: options
                .record_dir
                .clone()
                .unwrap_or_else(session::default_root),
            notice: None,
            bench: None,
            _redraw: Vec::new(),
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
        self._redraw
            .push(cx.observe(&receiver, |_, _, cx| cx.notify()));
        let first_panel = self.first_panel;
        self.tabs
            .push(cx.new(|cx| ReceiverTab::new(receiver, first_panel, cx)));
        self.active = self.tabs.len() - 1;
        cx.notify();
    }

    pub fn receivers(&self, cx: &App) -> Vec<Entity<Receiver>> {
        self.tabs
            .iter()
            .map(|tab| tab.read(cx).receiver().clone())
            .collect()
    }

    fn is_recording(&self, cx: &App) -> bool {
        self.receivers(cx)
            .iter()
            .any(|receiver| receiver.read(cx).link().recording.is_some())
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

    /// Opens every u-blox USB receiver that has no tab yet.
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
    /// folder gets one file for each receiver.
    fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        let recording = self.is_recording(cx);
        let session = self.new_session();
        let mut live = 0;
        for (ix, receiver) in self.receivers(cx).iter().enumerate() {
            let receiver = receiver.read(cx);
            if !receiver.source().is_live() {
                continue;
            }
            live += 1;
            receiver.send(if recording {
                Command::StopRecording
            } else {
                Command::StartRecording(session.file_for(ix + 1, &receiver.label()))
            });
        }
        self.notice = (live == 0).then(|| "No live receiver to record.".into());
        cx.notify();
    }

    fn close_active_tab(&mut self, cx: &mut Context<Self>) {
        if self.active < self.tabs.len() {
            // Dropping the tab stops the thread of its receiver.
            self.tabs.remove(self.active);
            drop(self._redraw.remove(self.active));
            self.active = self.active.min(self.tabs.len().saturating_sub(1));
            cx.notify();
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(bench) = &self.bench {
            bench.on_render(window, cx);
        }
        let recording = self.is_recording(cx);
        let record = Button::new("record")
            .small()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_recording(cx)));
        let record = if recording {
            record.danger().label("Stop recording")
        } else {
            record.label("Record")
        };

        let receiver_tabs = self.receivers(cx).into_iter().map(|receiver| {
            let receiver = receiver.read(cx);
            let summary = overview::summarize(receiver.snapshot());
            Tab::new()
                .label(receiver.label())
                .suffix(overview::badges(&summary, cx))
        });
        let receiver_tabs: Vec<Tab> = receiver_tabs.collect();
        let body = match self.tabs.get(self.active) {
            Some(tab) => div().flex_1().overflow_hidden().child(tab.clone()),
            None => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("No receiver connected. Connect a receiver or open a .ubx file."),
        };

        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                h_flex()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .items_center()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("ubloxide"))
                    .child(
                        Button::new("connect")
                            .small()
                            .primary()
                            .label("Connect")
                            .on_click(cx.listener(|this, _, _, cx| this.connect_receivers(cx))),
                    )
                    .child(
                        Button::new("open")
                            .small()
                            .label("Open file")
                            .on_click(cx.listener(|this, _, _, cx| this.open_files(cx))),
                    )
                    .child(record)
                    .child(
                        Button::new("close")
                            .small()
                            .ghost()
                            .label("Close tab")
                            .on_click(cx.listener(|this, _, _, cx| this.close_active_tab(cx))),
                    )
                    .children(self.notice.clone().map(|notice| {
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(notice)
                    })),
            )
            .child(
                TabBar::new("receivers")
                    .selected_index(self.active)
                    .children(receiver_tabs)
                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                        this.active = *ix;
                        cx.notify();
                    })),
            )
            .child(body)
    }
}
