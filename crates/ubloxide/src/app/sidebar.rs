//! The list at the left of the window: every view, chart, and message type
//! of the receiver on screen. A click opens the item in a tab.

use gnss_core::state::ReceiverState;
use gnss_core::state::messages::MessageStats;
use gnss_core::time::StreamTime;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::tab::ReceiverTab;
use super::workspace::Workspace;
use crate::panels::{Group, PanelId};

pub const WIDTH: Pixels = px(232.);
/// A message type with no frame in this time is shown as stopped.
const STALE_S: f64 = 5.;

pub fn render(tab: &Entity<ReceiverTab>, cx: &mut Context<Workspace>) -> impl IntoElement {
    let theme = cx.theme();
    let (bg, border, muted) = (theme.sidebar, theme.sidebar_border, theme.muted_foreground);
    let active = tab.read(cx).active_panel().cloned();
    let receiver = tab.read(cx).receiver().read(cx);
    let label = receiver.label();
    let state = receiver.state().clone();

    let group = |title: &'static str, icon: IconName| {
        h_flex()
            .gap_2()
            .px_3()
            .pt_3()
            .pb_1()
            .text_xs()
            .text_color(muted)
            .child(Icon::new(icon).size_3p5())
            .child(title)
    };
    let fixed = |group_of: Group, cx: &App| {
        PanelId::ALL
            .into_iter()
            .filter(|id| id.group() == group_of)
            .map(|id| item(tab, id, None, active.as_ref(), cx))
            .collect::<Vec<_>>()
    };
    let views = fixed(Group::Views, cx);
    let charts = fixed(Group::Charts, cx);
    let tools = fixed(Group::Tools, cx);
    let messages: Vec<_> = message_rows(&state)
        .into_iter()
        .map(|(name, rate)| item(tab, PanelId::Message(name), Some(rate), active.as_ref(), cx))
        .collect();
    let no_messages = messages.is_empty();

    v_flex()
        .w(WIDTH)
        .flex_shrink_0()
        .h_full()
        .bg(bg)
        .border_r_1()
        .border_color(border)
        .child(
            h_flex()
                .h(px(34.))
                .flex_shrink_0()
                .px_3()
                .border_b_1()
                .border_color(border)
                .text_sm()
                .text_color(muted)
                .child(label),
        )
        .child(
            v_flex()
                .id("sidebar-items")
                .flex_1()
                .overflow_y_scroll()
                .pb_3()
                .child(group("Views", IconName::LayoutDashboard))
                .children(views)
                .child(group("Charts", IconName::ChartPie))
                .children(charts)
                .child(group("Messages", IconName::Inbox))
                .when(no_messages, |list| {
                    list.child(
                        div()
                            .px_3()
                            .pl_8()
                            .text_sm()
                            .text_color(muted)
                            .child("None yet"),
                    )
                })
                .children(messages)
                .child(group("Tools", IconName::SquareTerminal))
                .children(tools),
        )
}

/// One row. `rate` is set for a message type: its text and whether it
/// still arrives.
fn item(
    tab: &Entity<ReceiverTab>,
    id: PanelId,
    rate: Option<(SharedString, bool)>,
    active: Option<&PanelId>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let selected = active == Some(&id);
    let stopped = rate.as_ref().is_some_and(|(_, live)| !live);
    let text = if stopped {
        theme.muted_foreground
    } else {
        theme.sidebar_foreground
    };
    let (hover, accent, bar) = (theme.list_hover, theme.sidebar_accent, theme.primary);
    let mono = theme.mono_font_family.clone();
    let muted = theme.muted_foreground;
    let is_message = matches!(id, PanelId::Message(_));
    let tab = tab.clone();
    let title = id.title();
    h_flex()
        .id(SharedString::from(format!("sidebar-{}-{title}", id.key())))
        .relative()
        .h(px(26.))
        .pl_8()
        .pr_3()
        .gap_2()
        .text_sm()
        .text_color(text)
        .cursor_pointer()
        .when(is_message, |row| row.font_family(mono).text_xs())
        .when(selected, |row| {
            row.bg(accent).child(
                div()
                    .absolute()
                    .left_0()
                    .top_1()
                    .bottom_1()
                    .w(px(2.))
                    .rounded_sm()
                    .bg(bar),
            )
        })
        .when(!selected, |row| row.hover(move |style| style.bg(hover)))
        .child(div().flex_1().truncate().child(title))
        .children(rate.map(|(rate, _)| div().text_xs().text_color(muted).child(rate)))
        .on_click(move |_, _, cx| tab.update(cx, |tab, cx| tab.open(id.clone(), cx)))
        .into_any_element()
}

/// Each message type that arrived, with its rate and whether it still
/// arrives.
fn message_rows(state: &ReceiverState) -> Vec<(SharedString, (SharedString, bool))> {
    let now = state.health.last_frame.unwrap_or_default();
    state
        .messages
        .iter()
        .map(|(name, stats)| {
            let live = now.seconds_since(stats.last_seen) <= STALE_S;
            let rate = match message_rate(stats, now) {
                Some(hz) if live => format_rate(hz),
                _ => "stopped".to_owned(),
            };
            (name.to_owned().into(), (rate.into(), live))
        })
        .collect()
}

/// Frames per second since the first frame of this type. The message
/// monitor slice replaces this with its rate over the last seconds.
fn message_rate(stats: &MessageStats, _now: StreamTime) -> Option<f64> {
    let span = stats.last_seen.seconds_since(stats.first_seen);
    (stats.count > 1 && span > 0.).then(|| (stats.count - 1) as f64 / span)
}

fn format_rate(hz: f64) -> String {
    if hz >= 9.95 {
        format!("{hz:.0} Hz")
    } else {
        format!("{hz:.1} Hz").replace(".0 Hz", " Hz")
    }
}

#[cfg(test)]
mod tests {
    use super::format_rate;

    #[test]
    fn writes_whole_rates_without_a_decimal() {
        assert_eq!(format_rate(1.0), "1 Hz");
        assert_eq!(format_rate(0.83), "0.8 Hz");
        assert_eq!(format_rate(25.0), "25 Hz");
        assert_eq!(format_rate(9.99), "10 Hz");
    }
}
