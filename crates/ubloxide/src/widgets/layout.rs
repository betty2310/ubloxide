//! The layout parts the panels share, so that they look the same.

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::*;

/// The body of a panel: a column with the usual padding.
pub fn panel_body() -> Div {
    v_flex().size_full().p_3().gap_3()
}

/// A small heading above a group of values.
pub fn heading(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// Rows of a name and its value.
pub fn field_table(rows: impl IntoIterator<Item = (SharedString, SharedString)>, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .gap_1()
        .text_sm()
        .children(rows.into_iter().map(|(name, value)| {
            h_flex()
                .gap_3()
                .child(
                    div()
                        .w(px(150.))
                        .flex_shrink_0()
                        .text_color(muted)
                        .child(name),
                )
                .child(div().child(value))
        }))
}

/// A note in the place of data that did not arrive yet.
pub fn placeholder(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// Text in the fixed-width font, for hex bytes and aligned numbers.
pub fn mono(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_sm()
        .child(text.into())
}
