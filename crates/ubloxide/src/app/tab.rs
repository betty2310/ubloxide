//! The receivers open in the window and the tabs of their panels. All
//! receivers share one tab bar: each tab shows one panel of one receiver,
//! and names both. The replay bar that floats over the panel is the one of
//! the receiver of the selected tab.

use std::collections::HashMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use super::empty_state;
use super::message_setup::ReceiverSetup;
use super::receiver::Receiver;
use super::workspace::Workspace;
use crate::panels::PanelId;
use crate::panels::timeline::Timeline;
use crate::theme::palette;

/// One receiver open in the window, with its section in the sidebar.
pub struct OpenReceiver {
    receiver: Entity<Receiver>,
    /// Lives as long as the receiver is open: it holds the saved output
    /// rates and restores them when a recording stops.
    setup: Entity<ReceiverSetup>,
    timeline: Entity<Timeline>,
    /// A panel is built when it is first shown, and kept while its tab is
    /// open, so that it keeps its own state, such as a selected row.
    panels: HashMap<PanelId, AnyView>,
    /// Picks the color of the receiver in the sidebar and in its tabs. It
    /// does not change when another receiver closes.
    color_ix: usize,
    /// The sidebar shows the items of the receiver.
    pub expanded: bool,
    /// Redraws the window when the receiver has news.
    _redraw: Subscription,
}

impl OpenReceiver {
    pub fn new(receiver: Entity<Receiver>, color_ix: usize, cx: &mut Context<Workspace>) -> Self {
        Self {
            _redraw: cx.observe(&receiver, |_, _, cx| cx.notify()),
            timeline: cx.new(|cx| Timeline::new(receiver.clone(), cx)),
            setup: cx.new(|cx| ReceiverSetup::new(receiver.clone(), cx)),
            receiver,
            panels: HashMap::new(),
            color_ix,
            expanded: true,
        }
    }

    pub fn receiver(&self) -> &Entity<Receiver> {
        &self.receiver
    }

    pub fn setup(&self) -> &Entity<ReceiverSetup> {
        &self.setup
    }

    pub fn color(&self, cx: &App) -> Hsla {
        let series = palette(cx).series;
        series[self.color_ix % series.len()]
    }

    /// The panel, built the first time it is asked for.
    fn panel(&mut self, panel: &PanelId, cx: &mut App) -> AnyView {
        let receiver = self.receiver.clone();
        self.panels
            .entry(panel.clone())
            .or_insert_with(|| panel.build(receiver, cx))
            .clone()
    }

    pub fn forget(&mut self, panel: &PanelId) {
        self.panels.remove(panel);
    }
}

/// One tab: a panel of one receiver.
#[derive(Clone, PartialEq)]
pub struct OpenTab {
    pub receiver: Entity<Receiver>,
    pub panel: PanelId,
}

/// A thin bar in the color of a receiver.
pub fn color_mark(color: Hsla) -> Div {
    div()
        .w(px(3.))
        .h(px(12.))
        .flex_shrink_0()
        .rounded_sm()
        .bg(color)
}

/// The tab bar, the panel of the selected tab, and the replay bar of its
/// receiver.
pub fn render(
    open: &mut [OpenReceiver],
    tabs: &[OpenTab],
    active_tab: Option<usize>,
    cx: &mut Context<Workspace>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (muted, mono) = (theme.muted_foreground, theme.mono_font_family.clone());
    let find = |receiver: &Entity<Receiver>, open: &[OpenReceiver]| {
        open.iter().position(|o| o.receiver() == receiver)
    };

    let tab_items: Vec<Tab> = tabs
        .iter()
        .enumerate()
        .filter_map(|(ix, tab)| {
            let owner = &open[find(&tab.receiver, open)?];
            let close = Button::new(("close-tab", ix))
                .ghost()
                .xsmall()
                .icon(IconName::Close)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.close_tab(ix, cx);
                }));
            let suffix = h_flex()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(owner.receiver.read(cx).label()),
                )
                .child(close);
            let item = Tab::new()
                .prefix(color_mark(owner.color(cx)))
                .label(tab.panel.title())
                .suffix(suffix);
            Some(if matches!(tab.panel, PanelId::Message(_)) {
                item.font_family(mono.clone())
            } else {
                item
            })
        })
        .collect();

    let selected = active_tab
        .and_then(|ix| tabs.get(ix))
        .and_then(|tab| Some((find(&tab.receiver, open)?, tab.panel.clone())));
    let (body, timeline) = match selected {
        Some((owner, panel)) => {
            let owner = &mut open[owner];
            let view = owner.panel(&panel, cx);
            (div().size_full().child(view), Some(owner.timeline.clone()))
        }
        None => (
            empty_state::render(
                "Nothing open",
                "Pick a view, a chart, or a message type of a receiver in the sidebar.",
                div(),
                cx,
            ),
            None,
        ),
    };

    v_flex()
        .size_full()
        .child(
            TabBar::new("panels")
                .selected_index(active_tab.unwrap_or(usize::MAX))
                .children(tab_items)
                .on_click(cx.listener(|this, ix: &usize, _, cx| this.select_tab(*ix, cx))),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(body)
                .children(timeline),
        )
}
