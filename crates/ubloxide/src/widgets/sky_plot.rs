//! The sky plot and its legend, in the colors of the theme.
//!
//! The plot fills its parent and stays round. North is up and east is
//! right. Rings mark 0°, 30°, and 60° of elevation. Each satellite is a dot
//! in the color of its constellation with its name beside it: filled when
//! the receiver uses it, a ring when it only tracks it.

use gnss_core::msg::Gnss;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::*;

use super::paint::{Anchor, Label, circle, line};
use super::polar::sky_position;
use crate::theme::palette;

const DOT_RADIUS: f32 = 5.;
/// Room outside the horizon ring for the N, E, S, and W letters.
const MARGIN: f32 = 20.;

/// One satellite on the plot. Leave out satellites with no elevation.
#[derive(Clone, Debug, PartialEq)]
pub struct SkySat {
    /// Such as "G12".
    pub label: SharedString,
    pub gnss: Gnss,
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub used: bool,
}

/// The name of a constellation for legends.
pub fn gnss_name(gnss: Gnss) -> &'static str {
    match gnss {
        Gnss::Gps => "GPS",
        Gnss::Sbas => "SBAS",
        Gnss::Galileo => "Galileo",
        Gnss::BeiDou => "BeiDou",
        Gnss::Qzss => "QZSS",
        Gnss::Glonass => "GLONASS",
        Gnss::NavIc => "NavIC",
        Gnss::Other(_) => "Other",
    }
}

#[derive(Clone)]
struct Style {
    disc: Hsla,
    ring: Hsla,
    spoke: Hsla,
    background: Hsla,
    label: Hsla,
    north: Hsla,
    text: Hsla,
    family: SharedString,
    mono: SharedString,
}

/// The plot. Give its parent a size: the plot takes all of it.
pub fn sky_plot(satellites: Vec<SkySat>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let style = Style {
        disc: theme.muted.opacity(0.45),
        ring: theme.border,
        spoke: theme.border.opacity(0.5),
        background: theme.background,
        label: theme.muted_foreground,
        north: theme.primary,
        text: theme.foreground,
        family: theme.font_family.clone(),
        mono: theme.mono_font_family.clone(),
    };
    let colors: Vec<Hsla> = satellites
        .iter()
        .map(|sat| palette(cx).gnss(sat.gnss))
        .collect();
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| paint(bounds, &satellites, &colors, &style, window, cx),
    )
    .size_full()
}

fn paint(
    bounds: Bounds<Pixels>,
    satellites: &[SkySat],
    colors: &[Hsla],
    style: &Style,
    window: &mut Window,
    cx: &mut App,
) {
    let center = bounds.center();
    let radius = bounds.size.width.min(bounds.size.height) / 2. - px(MARGIN);
    if radius <= px(20.) {
        return;
    }
    let at = |x: f32, y: f32| point(center.x + radius * x, center.y + radius * y);

    circle(center, radius, style.disc, style.ring, px(1.), window);
    for fraction in [2. / 3., 1. / 3.] {
        circle(
            center,
            radius * fraction,
            transparent_black(),
            style.ring,
            px(1.),
            window,
        );
    }
    // A spoke every 30°. The four main ones cross the center; the others
    // start at the 60° ring, so that the center stays clear.
    for step in 0..12 {
        let (x, y) = sky_position(step as f32 * 30., 0.);
        let inner = if step % 3 == 0 { 0. } else { 1. / 3. };
        line(at(x * inner, y * inner), at(x, y), style.spoke, window);
    }

    let small = |text: &str, color: Hsla, weight: FontWeight| Label {
        text: text.to_owned().into(),
        size: px(11.),
        color,
        family: style.family.clone(),
        weight,
    };
    let edge = 1. + 11. / f32::from(radius);
    for (text, azimuth) in [("N", 0.), ("E", 90.), ("S", 180.), ("W", 270.)] {
        let (x, y) = sky_position(azimuth, 0.);
        let color = if text == "N" {
            style.north
        } else {
            style.label
        };
        small(text, color, FontWeight::SEMIBOLD).paint(
            at(x * edge, y * edge),
            Anchor::Center,
            window,
            cx,
        );
    }
    for elevation in [0., 30., 60.] {
        let (_, y) = sky_position(0., elevation);
        let text = format!("{elevation}°");
        small(&text, style.label, FontWeight::NORMAL).paint(
            point(center.x + px(4.), center.y + radius * y + px(8.)),
            Anchor::Left,
            window,
            cx,
        );
    }

    for (sat, color) in satellites.iter().zip(colors) {
        let (x, y) = sky_position(sat.azimuth_deg, sat.elevation_deg);
        let dot = at(x, y);
        if sat.used {
            circle(
                dot,
                px(DOT_RADIUS + 1.),
                *color,
                style.background,
                px(2.),
                window,
            );
        } else {
            circle(
                dot,
                px(DOT_RADIUS),
                style.background,
                *color,
                px(2.),
                window,
            );
        }
        Label {
            text: sat.label.clone(),
            size: px(11.),
            color: style.text,
            family: style.mono.clone(),
            weight: FontWeight::MEDIUM,
        }
        .paint(
            point(dot.x + px(DOT_RADIUS + 4.), dot.y),
            Anchor::Left,
            window,
            cx,
        );
    }
}

/// The constellations on the plot and what filled and hollow dots mean.
pub fn sky_legend(satellites: &[SkySat], cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let mut systems: Vec<Gnss> = satellites.iter().map(|sat| sat.gnss).collect();
    systems.sort();
    systems.dedup();
    let dot = |fill: Hsla, border: Hsla| {
        div()
            .size(px(9.))
            .rounded_full()
            .bg(fill)
            .border_2()
            .border_color(border)
    };
    let item = |mark: Div, text: &'static str, color: Hsla| {
        h_flex().gap_1p5().text_color(color).child(mark).child(text)
    };
    h_flex()
        .flex_wrap()
        .gap_x_3()
        .gap_y_1()
        .text_xs()
        .children(systems.into_iter().map(|gnss| {
            let color = palette(cx).gnss(gnss);
            item(dot(color, color), gnss_name(gnss), theme.foreground)
        }))
        .child(item(dot(muted, muted), "used", muted))
        .child(item(dot(transparent_black(), muted), "tracked", muted))
}
