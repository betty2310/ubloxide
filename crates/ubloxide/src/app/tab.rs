//! The tab of one receiver: its panels, and the replay controls for a file.

use std::collections::HashMap;

use gnss_link::task::TaskState;
use gnss_link::tasks::identify::Identify;
use gnss_link::tasks::msgout::EnableAllMessages;
use gnss_link::{Command, LinkState};
use gpui_kit::component::button::Button;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use super::receiver::Receiver;
use crate::panels::timeline::Timeline;
use crate::panels::{PanelId, redraw_on_snapshot};

pub struct ReceiverTab {
    receiver: Entity<Receiver>,
    active: PanelId,
    /// A panel is built when it is first shown.
    panels: HashMap<PanelId, AnyView>,
    timeline: Entity<Timeline>,
    _redraw: Subscription,
}

impl ReceiverTab {
    pub fn new(receiver: Entity<Receiver>, first: PanelId, cx: &mut Context<Self>) -> Self {
        Self {
            timeline: cx.new(|cx| Timeline::new(receiver.clone(), cx)),
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
            active: first,
            panels: HashMap::new(),
        }
    }

    pub fn receiver(&self) -> &Entity<Receiver> {
        &self.receiver
    }

    /// One line on the state of the link, the receiver type, and the newest
    /// task.
    fn status_line(&self, cx: &App) -> String {
        let receiver = self.receiver.read(cx);
        let link = receiver.link();
        let mut parts = vec![match &link.state {
            LinkState::Connecting => "Connecting".to_owned(),
            LinkState::Open => "Open".to_owned(),
            LinkState::Ended => "End of file".to_owned(),
            LinkState::Failed(why) => format!("Failed: {why}"),
        }];
        if let Some(module) = receiver.state().device.module() {
            parts.push(module.to_owned());
        }
        if let Some(task) = &link.task {
            parts.push(match &task.state {
                TaskState::Running => format!("{}: in work", task.name),
                TaskState::Done => format!("{}: done", task.name),
                TaskState::Failed(why) => format!("{}: {why}", task.name),
            });
        }
        parts.extend(link.recording_error.clone());
        parts.extend(link.send_error.clone());
        parts.join(" · ")
    }
}

impl Render for ReceiverTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active;
        if !self.panels.contains_key(&active) {
            let panel = active.build(self.receiver.clone(), cx);
            self.panels.insert(active, panel);
        }
        let panel = self.panels[&active].clone();
        let is_live = self.receiver.read(cx).source().is_live();
        let muted = cx.theme().muted_foreground;

        let run = |id: &'static str, label: &'static str, cx: &mut Context<Self>| {
            Button::new(id)
                .small()
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let command = match id {
                        "identify" => Command::Run(Box::new(Identify)),
                        _ => Command::Run(Box::new(EnableAllMessages)),
                    };
                    this.receiver.read(cx).send(command);
                }))
        };
        let live_buttons = is_live.then(|| {
            [
                run("identify", "Identify", cx),
                run("all-on", "All messages on", cx),
            ]
        });

        v_flex()
            .size_full()
            .child(
                h_flex()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .text_sm()
                    .text_color(muted)
                    .child(div().flex_1().child(self.status_line(cx)))
                    .children(live_buttons.into_iter().flatten()),
            )
            .child(
                TabBar::new("panels")
                    .selected_index(
                        PanelId::ALL
                            .iter()
                            .position(|&id| id == active)
                            .unwrap_or(0),
                    )
                    .children(PanelId::ALL.map(|id| Tab::new().label(id.title())))
                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                        this.active = PanelId::ALL[*ix];
                        cx.notify();
                    })),
            )
            .child(div().flex_1().overflow_hidden().child(panel))
            .child(self.timeline.clone())
    }
}
