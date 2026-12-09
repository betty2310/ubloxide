//! The work area of one receiver: a tab for each panel that the user
//! opened from the sidebar, the panel of the selected tab, and the replay
//! controls for a file.

use std::collections::HashMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, v_flex};
use gpui_kit::*;

use super::empty_state;
use super::message_setup::{AllMessagesOn, IdentifyReceiver, ReceiverSetup, RestoreMessages};
use super::receiver::Receiver;
use crate::panels::PanelId;
use crate::panels::timeline::Timeline;

pub struct ReceiverTab {
    receiver: Entity<Receiver>,
    /// Lives as long as the receiver is open: it holds the saved output
    /// rates and restores them when a recording stops.
    setup: Entity<ReceiverSetup>,
    /// The open tabs, in the order of the tab bar.
    open: Vec<PanelId>,
    active: Option<usize>,
    /// A panel is built when it is first shown, and kept while its tab is
    /// open, so that it keeps its own state, such as a selected row.
    panels: HashMap<PanelId, AnyView>,
    timeline: Entity<Timeline>,
}

impl ReceiverTab {
    pub fn new(receiver: Entity<Receiver>, first: PanelId, cx: &mut Context<Self>) -> Self {
        Self {
            timeline: cx.new(|cx| Timeline::new(receiver.clone(), cx)),
            setup: cx.new(|cx| ReceiverSetup::new(receiver.clone(), cx)),
            receiver,
            open: vec![first],
            active: Some(0),
            panels: HashMap::new(),
        }
    }

    pub fn receiver(&self) -> &Entity<Receiver> {
        &self.receiver
    }

    pub fn setup(&self) -> &Entity<ReceiverSetup> {
        &self.setup
    }

    pub fn active_panel(&self) -> Option<&PanelId> {
        self.open.get(self.active?)
    }

    /// Shows the panel, in a new tab when it has none.
    pub fn open(&mut self, panel: PanelId, cx: &mut Context<Self>) {
        let ix = match self.open.iter().position(|open| *open == panel) {
            Some(ix) => ix,
            None => {
                self.open.push(panel);
                self.open.len() - 1
            }
        };
        self.active = Some(ix);
        cx.notify();
    }

    fn close(&mut self, ix: usize, cx: &mut Context<Self>) {
        let panel = self.open.remove(ix);
        self.panels.remove(&panel);
        self.active = match self.active {
            _ if self.open.is_empty() => None,
            Some(active) if active > ix => Some(active - 1),
            Some(active) => Some(active.min(self.open.len() - 1)),
            None => None,
        };
        cx.notify();
    }
}

impl Render for ReceiverTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.active_panel().cloned() {
            Some(panel) => {
                if !self.panels.contains_key(&panel) {
                    let view = panel.build(self.receiver.clone(), cx);
                    self.panels.insert(panel.clone(), view);
                }
                div().size_full().child(self.panels[&panel].clone())
            }
            None => empty_state::render(
                "Nothing open",
                "Pick a view, a chart, or a message type in the sidebar.",
                div(),
                cx,
            ),
        };
        let tabs = self.open.iter().enumerate().map(|(ix, panel)| {
            let close = Button::new(("close-tab", ix))
                .ghost()
                .xsmall()
                .icon(IconName::Close)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.close(ix, cx);
                }));
            let tab = Tab::new().label(panel.title()).suffix(close);
            if matches!(panel, PanelId::Message(_)) {
                tab.font_family(cx.theme().mono_font_family.clone())
            } else {
                tab
            }
        });
        let tabs: Vec<Tab> = tabs.collect();

        v_flex()
            .size_full()
            .on_action(
                cx.listener(|this, _: &IdentifyReceiver, _, cx| this.setup.read(cx).identify(cx)),
            )
            .on_action(
                cx.listener(|this, _: &AllMessagesOn, _, cx| {
                    this.setup.read(cx).all_messages_on(cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &RestoreMessages, _, cx| this.setup.read(cx).restore(cx)),
            )
            .child(
                TabBar::new("panels")
                    .selected_index(self.active.unwrap_or(usize::MAX))
                    .children(tabs)
                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                        this.active = Some(*ix);
                        cx.notify();
                    })),
            )
            .child(div().flex_1().min_h_0().overflow_hidden().child(body))
            .child(self.timeline.clone())
    }
}
