//! Every message type with its count and age, and the decoded fields of the
//! selected type. Owner: the message monitor slice.
//!
//! Stub: a plain list with no rates and no sorting.

use gnss_core::msg;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::format::hex;
use crate::widgets::layout::{field_table, heading, mono, panel_body, placeholder};

const RAW_BYTES_SHOWN: usize = 64;

pub struct MessagesPanel {
    receiver: Entity<Receiver>,
    /// The name of the selected message type.
    selected: Option<SharedString>,
    _redraw: Subscription,
}

impl MessagesPanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
            selected: None,
        }
    }
}

impl Render for MessagesPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let state = &snapshot.state;
        if state.messages.iter().len() == 0 {
            return panel_body().child(placeholder("No message yet.", cx));
        }
        let now = state.health.last_frame.unwrap_or_default();
        let highlight = cx.theme().accent;

        let rows: Vec<_> = state
            .messages
            .iter()
            .enumerate()
            .map(|(ix, (name, stats))| {
                let name = SharedString::from(name.to_owned());
                let is_selected = self.selected.as_ref() == Some(&name);
                let clicked = name.clone();
                h_flex()
                    .id(("message", ix))
                    .gap_3()
                    .px_2()
                    .text_sm()
                    .when(is_selected, |row| row.bg(highlight))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(clicked.clone());
                        cx.notify();
                    }))
                    .child(div().w(px(150.)).child(name))
                    .child(div().w(px(70.)).child(stats.count.to_string()))
                    .child(format!("{:.1} s ago", now.seconds_since(stats.last_seen)))
            })
            .collect();

        let selected = self
            .selected
            .as_ref()
            .and_then(|name| state.messages.get(name));
        let details = match selected {
            Some(stats) => {
                let fields = msg::decode(&stats.last).fields();
                let rows = fields
                    .into_iter()
                    .map(|field| (field.name.into(), field.value.into()));
                v_flex()
                    .gap_2()
                    .child(heading(format!("{} bytes", stats.last.bytes.len()), cx))
                    .child(field_table(rows, cx))
                    .child(mono(hex(&stats.last.bytes, RAW_BYTES_SHOWN), cx))
            }
            None => placeholder("Select a message type to see its fields.", cx),
        };

        panel_body()
            .flex_row()
            .child(
                v_flex()
                    .id("message-list")
                    .w(px(360.))
                    .h_full()
                    .overflow_y_scroll()
                    .child(heading("Type, count, age", cx))
                    .children(rows),
            )
            .child(div().flex_1().child(details))
    }
}
