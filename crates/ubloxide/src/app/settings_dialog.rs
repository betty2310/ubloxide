//! Settings take effect as soon as the user picks them. Closing the dialog
//! just returns focus to the workspace.

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{
    ActiveTheme as _, IndexPath, Selectable as _, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::update::{self, Updater};
use crate::settings::{FontChoice, Settings, ThemeChoice};
use crate::theme;
use crate::widgets::layout::heading;

impl SelectItem for FontChoice {
    type Value = Self;

    fn title(&self) -> SharedString {
        SharedString::new(self.label())
    }

    fn value(&self) -> &Self {
        self
    }
}

type Families = SearchableVec<FontChoice>;

struct SettingsView {
    family: Entity<SelectState<Families>>,
    updater: Entity<Updater>,
    _selection: Subscription,
    _updates: Subscription,
}

pub fn open(updater: Entity<Updater>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let mut fonts = FontChoice::NAMED.to_vec();
        fonts.extend(
            theme::installed_fonts(cx)
                .into_iter()
                .map(FontChoice::Family),
        );
        let selected = fonts
            .iter()
            .position(|font| *font == cx.global::<Settings>().font)
            .map(|ix| IndexPath::default().row(ix));
        let family = cx.new(|cx| {
            SelectState::new(Families::new(fonts), selected, window, cx).searchable(true)
        });
        let selection = cx.subscribe_in(
            &family,
            window,
            |_, _, event: &SelectEvent<Families>, window, cx| {
                if let SelectEvent::Confirm(Some(font)) = event {
                    change(|settings| settings.font = font.clone(), window, cx);
                }
            },
        );
        SettingsView {
            family,
            _selection: selection,
            _updates: cx.observe(&updater, |_, _, cx| cx.notify()),
            updater,
        }
    });
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .title(div().font_family(theme::JETBRAINS_MONO).child("Settings"))
            .centered()
            .w(px(500.))
            .on_ok(|_, _, _| false)
            .child(view.clone())
            .footer(
                h_flex()
                    .font_family(theme::JETBRAINS_MONO)
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("Changes apply immediately."),
                    )
                    .child(
                        Button::new("settings-done")
                            .primary()
                            .small()
                            .w(px(80.))
                            .label("Done")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
            )
    });
}

fn change(edit: impl FnOnce(&mut Settings), window: &mut Window, cx: &mut App) {
    let mut settings = cx.global::<Settings>().clone();
    edit(&mut settings);
    let _ = settings.save();
    cx.set_global(settings);
    theme::apply(Some(window), cx);
}

fn row(label: &'static str, control: impl IntoElement) -> Div {
    h_flex()
        .gap_3()
        .child(div().w(px(80.)).flex_shrink_0().child(label))
        .child(div().flex_1().min_w_0().child(control))
}

fn choices<T: Copy + PartialEq + 'static>(
    label: &'static str,
    items: impl IntoIterator<Item = (&'static str, T)>,
    current: T,
    set: fn(&mut Settings, T),
) -> Div {
    let buttons = items.into_iter().enumerate().map(|(ix, (name, value))| {
        Button::new((label, ix))
            .flex_1()
            .label(name)
            .selected(value == current)
            .when(value == current, |button| button.primary())
            .on_click(move |_, window, cx| change(|s| set(s, value), window, cx))
    });
    row(
        label,
        ButtonGroup::new(label).small().w_full().children(buttons),
    )
}

fn preview(cx: &App) -> Div {
    let theme = cx.theme();
    let note = match &cx.global::<Settings>().font {
        FontChoice::Family(_) if theme.font_family == theme::JETBRAINS_MONO => {
            Some("Using JetBrains Mono")
        }
        FontChoice::Family(_) => Some("Closest available weight and style"),
        _ => None,
    };
    let sample = |name: &'static str, value: &'static str| {
        h_flex()
            .justify_between()
            .child(name)
            .child(div().font(theme::data_font(cx)).child(value))
    };
    v_flex()
        .rounded_md()
        .bg(theme.muted)
        .px_3()
        .py_2()
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .child(heading("Preview", cx))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .children(note),
                ),
        )
        .child(
            v_flex()
                .font(theme::body_font(theme.font_family.clone(), cx))
                .text_base()
                .child(sample("Latitude", "21.028511° N"))
                .child(sample("Longitude", "105.804817° E")),
        )
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = cx.global::<Settings>();
        let placeholder = if self.family.read(cx).selected_value().is_none() {
            format!("{} unavailable", current.font.label())
        } else {
            "Choose a font".to_string()
        };
        let themes = ThemeChoice::ALL.map(|choice| (choice.label(), choice));
        let styles = [("Normal", FontStyle::Normal), ("Italic", FontStyle::Italic)];
        let section = |name| {
            v_flex()
                .gap_2()
                .pt_3()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(heading(name, cx))
        };
        v_flex()
            // Keep the controls readable even when previewing a symbol font.
            .font_family(theme::JETBRAINS_MONO)
            .text_sm()
            .gap_3()
            .child(choices("Theme", themes, current.theme, |s, v| s.theme = v))
            .child(
                section("Font")
                    .child(row(
                        "Family",
                        Select::new(&self.family)
                            .small()
                            .w_full()
                            .accessibility_label("Font family")
                            .search_placeholder("Search fonts")
                            .empty(|_, cx| {
                                div()
                                    .p_3()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("No matching fonts")
                            })
                            .placeholder(placeholder),
                    ))
                    .child(choices(
                        "Weight",
                        Settings::WEIGHTS,
                        current.font_weight,
                        |s, v| s.font_weight = v,
                    ))
                    .child(choices("Style", styles, current.font_style, |s, v| {
                        s.font_style = v
                    }))
                    .child(preview(cx)),
            )
            .child(section("Updates").child(update::settings_controls(&self.updater, cx)))
    }
}
