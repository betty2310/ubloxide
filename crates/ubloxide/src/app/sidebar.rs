//! The list at the left of the window: a section for each open receiver,
//! as a project in a multi-root workspace. A section lists every view,
//! chart, and message type of its receiver, and a click opens the item in a
//! tab of the focused pane. A row can also be dragged into a pane, or onto
//! a pane's edge to open it in a new split. The menu of a section has the
//! actions of that receiver.

use gnss_core::state::ReceiverState;
use gnss_link::tasks::reset::ResetKind;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::connect;
use super::message_setup::ReceiverSetup;
use super::overview;
use super::receiver::Receiver;
use super::tab::{Mode, OpenReceiver, OpenTab, TabPreview, receiver_orb_with_tip};
use super::workspace::{Workspace, device_text};
use crate::panels::{Group, PanelId};

pub const WIDTH: Pixels = px(232.);

pub fn render(
    open: &[OpenReceiver],
    active_tab: Option<&OpenTab>,
    shown: &[OpenTab],
    cx: &mut Context<Workspace>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (bg, border) = (theme.sidebar, theme.sidebar_border);
    let sections: Vec<AnyElement> = open
        .iter()
        .enumerate()
        .map(|(ix, open)| section(ix, open, active_tab, shown, cx))
        .collect();
    v_flex()
        .w(WIDTH)
        .flex_shrink_0()
        .h_full()
        .bg(bg)
        .border_r_1()
        .border_color(border)
        .child(
            v_flex()
                .id("sidebar-items")
                .flex_1()
                .overflow_y_scroll()
                .pb_3()
                .children(sections),
        )
}

/// The header of one receiver and, when it is open, its items.
fn section(
    ix: usize,
    open: &OpenReceiver,
    active_tab: Option<&OpenTab>,
    shown: &[OpenTab],
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let receiver = open.receiver().clone();
    let (label, module, live, mode, summary, state) = {
        let receiver = receiver.read(cx);
        (
            receiver.label(),
            connect::module(receiver),
            receiver.source().is_live(),
            Mode::of(receiver),
            overview::summarize(receiver.snapshot()),
            receiver.state().clone(),
        )
    };
    let theme = cx.theme();
    let (muted, fg, hover) = (
        theme.muted_foreground,
        theme.sidebar_foreground,
        theme.list_hover,
    );
    let active = active_tab
        .filter(|tab| tab.receiver == receiver)
        .map(|tab| tab.panel.clone());
    // The panels of this receiver that other panes show.
    let shown: Vec<PanelId> = shown
        .iter()
        .filter(|tab| tab.receiver == receiver)
        .map(|tab| tab.panel.clone())
        .collect();
    let color = open.color(cx);

    let header = h_flex()
        .h(px(30.))
        .pr_1()
        .gap_1()
        .border_t_1()
        .border_color(theme.sidebar_border)
        .when(ix == 0, |row| row.border_t_0())
        .child(
            h_flex()
                .id(("sidebar-receiver", ix))
                .flex_1()
                .min_w_0()
                .h_full()
                .pl_2()
                .gap_1p5()
                .text_sm()
                .text_color(fg)
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .child(
                    Icon::new(if open.expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .size_3()
                    .text_color(muted),
                )
                .child(receiver_orb_with_tip("orb", color, mode, cx))
                .child(div().min_w_0().truncate().child(label))
                .children(module.map(|module| device_text(module, cx).flex_shrink_0()))
                .child(overview::badges("marks", &summary, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_expanded(ix, cx))),
        )
        .child(receiver_menu(ix, live, open.setup().clone(), cx));

    if !open.expanded {
        return header.into_any_element();
    }

    let group = |title: &'static str, icon: IconName| {
        h_flex()
            .gap_2()
            .px_3()
            .pl_6()
            .pt_2()
            .pb_1()
            .text_xs()
            .text_color(muted)
            .child(Icon::new(icon).size_3p5())
            .child(title)
    };
    let workspace = cx.entity().downgrade();
    let fixed = |group_of: Group, cx: &App| {
        PanelId::ALL
            .into_iter()
            .filter(|id| id.group() == group_of)
            .map(|id| {
                let mark = mark(&id, active.as_ref(), &shown);
                item(&workspace, &receiver, color, id, None, mark, cx)
            })
            .collect::<Vec<_>>()
    };
    let views = fixed(Group::Views, cx);
    let charts = fixed(Group::Charts, cx);
    let tools = fixed(Group::Tools, cx);
    let messages: Vec<_> = message_rows(&state)
        .into_iter()
        .map(|(name, rate)| {
            let id = PanelId::Message(name);
            let mark = mark(&id, active.as_ref(), &shown);
            item(&workspace, &receiver, color, id, Some(rate), mark, cx)
        })
        .collect();
    let no_messages = messages.is_empty();

    v_flex()
        .child(header)
        .child(group("Views", IconName::LayoutDashboard))
        .children(views)
        .child(group("Charts", IconName::ChartPie))
        .children(charts)
        .child(group("Messages", IconName::Inbox))
        .when(no_messages, |list| {
            list.child(
                div()
                    .px_3()
                    .pl_12()
                    .text_sm()
                    .text_color(muted)
                    .child("None yet"),
            )
        })
        .children(messages)
        .child(group("Tools", IconName::SquareTerminal))
        .children(tools)
        .pb_2()
        .into_any_element()
}

/// The actions of one receiver: identify it, turn all messages on or
/// restore them, and restart it for a live one, and close it.
fn receiver_menu(
    ix: usize,
    live: bool,
    setup: Entity<ReceiverSetup>,
    cx: &mut Context<Workspace>,
) -> impl IntoElement + use<> {
    let has_saved = setup.read(cx).has_saved();
    let workspace = cx.entity().downgrade();
    Button::new(("receiver-menu", ix))
        .ghost()
        .xsmall()
        .icon(IconName::Ellipsis)
        .tooltip("Receiver actions")
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu: PopupMenu, _, _| {
            let mut menu = menu.min_w(px(200.));
            if live {
                let run = |run: fn(&ReceiverSetup, &App)| {
                    let setup = setup.clone();
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| run(setup.read(cx), cx)
                };
                let messages = if has_saved {
                    PopupMenuItem::new("Restore messages").on_click(run(ReceiverSetup::restore))
                } else {
                    PopupMenuItem::new("Turn on all messages")
                        .on_click(run(ReceiverSetup::all_messages_on))
                };
                menu = menu
                    .item(PopupMenuItem::new("Identify").on_click(run(ReceiverSetup::identify)))
                    .item(messages)
                    .separator();
                for kind in ResetKind::ALL {
                    let workspace = workspace.clone();
                    menu = menu.item(PopupMenuItem::new(kind.label()).on_click(move |_, _, cx| {
                        let _ = workspace
                            .update(cx, |this, cx| this.reset_receivers(Some(ix), kind, cx));
                    }));
                }
                menu = menu.separator();
            }
            let workspace = workspace.clone();
            menu.item(
                PopupMenuItem::new("Close this receiver").on_click(move |_, _, cx| {
                    let _ = workspace.update(cx, |this, cx| this.close_receiver(ix, cx));
                }),
            )
        })
}

/// How a row shows that its panel is on screen.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    None,
    /// The selected tab of the focused pane.
    Selected,
    /// The selected tab of another pane.
    Shown,
}

fn mark(id: &PanelId, active: Option<&PanelId>, shown: &[PanelId]) -> Mark {
    if active == Some(id) {
        Mark::Selected
    } else if shown.contains(id) {
        Mark::Shown
    } else {
        Mark::None
    }
}

/// One row. `rate` is set for a message type: its text and whether it
/// still arrives.
fn item(
    workspace: &WeakEntity<Workspace>,
    receiver: &Entity<Receiver>,
    color: Hsla,
    id: PanelId,
    rate: Option<(SharedString, bool)>,
    mark: Mark,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let selected = mark == Mark::Selected;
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
    let (workspace, receiver) = (workspace.clone(), receiver.clone());
    let title = id.title();
    h_flex()
        .id(SharedString::from(format!(
            "sidebar-{}-{}-{title}",
            receiver.entity_id(),
            id.key()
        )))
        .relative()
        .h(px(26.))
        .pl_10()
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
        .when(mark == Mark::Shown, |row| row.bg(hover.opacity(0.5)))
        .when(!selected, |row| row.hover(move |style| style.bg(hover)))
        .child(div().flex_1().truncate().child(title))
        .children(rate.map(|(rate, _)| div().text_xs().text_color(muted).child(rate)))
        .on_drag(
            OpenTab {
                receiver: receiver.clone(),
                panel: id.clone(),
            },
            move |tab, _, _, cx| TabPreview::build(tab, color, cx),
        )
        .on_click(move |_, _, cx| {
            let receiver = receiver.clone();
            let _ = workspace.update(cx, |this, cx| this.open_tab(receiver, id.clone(), cx));
        })
        .into_any_element()
}

/// Each message type that arrived, with its rate and whether it still
/// arrives. The rate is the message monitor's rate over the last seconds,
/// so a type that stops goes to 0 Hz.
fn message_rows(state: &ReceiverState) -> Vec<(SharedString, (SharedString, bool))> {
    state
        .messages
        .rows()
        .into_iter()
        .map(|row| {
            let live = row.rate_hz > 0.;
            let rate = if live {
                format_rate(row.rate_hz)
            } else {
                "stopped".to_owned()
            };
            (SharedString::from(&row.name), (rate.into(), live))
        })
        .collect()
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
