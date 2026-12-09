//! The sky plot and the satellite list, from the newest NAV-SAT. Owner: the
//! sky and signals slice.
//!
//! The shared theme will move the drawing to `widgets/sky_plot.rs`, with a
//! color for each constellation and a legend. Until then `paint_sky` draws
//! the rings and a labeled dot for each satellite.

use gnss_core::msg::SatInfo;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::layout::{heading, panel_body, placeholder};
use crate::widgets::polar::sky_position;

const DOT_RADIUS: f32 = 5.0;
const LABEL_SIZE: f32 = 11.0;

pub struct SkyPanel {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl SkyPanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }
}

#[derive(Clone, Copy)]
struct SkyColors {
    ring: Hsla,
    label: Hsla,
    used: Hsla,
    unused: Hsla,
}

impl Render for SkyPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let satellites = snapshot.state.sky.satellites.clone();
        if !snapshot.state.sky.received {
            return panel_body().child(placeholder("No NAV-SAT message yet.", cx));
        }
        if satellites.is_empty() {
            return panel_body().child(placeholder(
                "The receiver reports no satellites: the newest NAV-SAT has 0 entries.",
                cx,
            ));
        }
        let theme = cx.theme();
        let colors = SkyColors {
            ring: theme.border,
            label: theme.foreground,
            used: theme.success,
            unused: theme.muted_foreground,
        };
        let muted = theme.muted_foreground;
        let placed = satellites
            .iter()
            .filter(|sat| sat.elevation_deg.is_some())
            .count();
        let used = satellites.iter().filter(|sat| sat.used).count();
        let rows: Vec<_> = satellites
            .iter()
            .map(|sat| {
                let elevation = sat
                    .elevation_deg
                    .map_or("?".to_owned(), |el| format!("{el}°"));
                h_flex()
                    .gap_3()
                    .text_sm()
                    .when(!sat.used, |row| row.text_color(muted))
                    .child(div().w(px(48.)).child(sat.label()))
                    .child(div().w(px(64.)).child(format!("{} dB-Hz", sat.cno_dbhz)))
                    .child(div().w(px(48.)).child(elevation))
                    .child(div().w(px(48.)).child(format!("{}°", sat.azimuth_deg)))
                    .child(if sat.used { "used" } else { "" })
            })
            .collect();

        panel_body()
            .flex_row()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| paint_sky(bounds, &satellites, colors, window, cx),
                )
                .flex_1()
                .h_full(),
            )
            .child(
                v_flex()
                    .id("satellite-list")
                    .w(px(380.))
                    .h_full()
                    .overflow_y_scroll()
                    .gap_1()
                    .child(heading(
                        format!(
                            "{} satellites, {used} used, {placed} on the plot (NAV-SAT)",
                            rows.len()
                        ),
                        cx,
                    ))
                    .child(heading("ID, C/N0, elevation, azimuth", cx))
                    .children(rows),
            )
    }
}

fn paint_sky(
    bounds: Bounds<Pixels>,
    satellites: &[SatInfo],
    colors: SkyColors,
    window: &mut Window,
    cx: &mut App,
) {
    let center = bounds.center();
    let radius = bounds.size.width.min(bounds.size.height) / 2. - px(DOT_RADIUS + 2.);
    if radius <= px(0.) {
        return;
    }
    // Rings at 0, 30, and 60 degrees of elevation.
    for fraction in [1., 2. / 3., 1. / 3.] {
        let ring = radius * fraction;
        window.paint_quad(quad(
            Bounds::centered_at(center, size(ring * 2., ring * 2.)),
            Corners::all(ring),
            transparent_black(),
            Edges::all(px(1.)),
            colors.ring,
            BorderStyle::default(),
        ));
    }
    let font = window.text_style().font();
    for sat in satellites {
        let Some(elevation) = sat.elevation_deg else {
            continue;
        };
        let (x, y) = sky_position(f32::from(sat.azimuth_deg), f32::from(elevation));
        let at = point(center.x + radius * x, center.y + radius * y);
        window.paint_quad(quad(
            Bounds::centered_at(at, size(px(DOT_RADIUS * 2.), px(DOT_RADIUS * 2.))),
            Corners::all(px(DOT_RADIUS)),
            if sat.used { colors.used } else { colors.unused },
            Edges::all(px(0.)),
            transparent_black(),
            BorderStyle::default(),
        ));

        // The ID to the right of the dot. GPUI caches the shaped text, so
        // this costs little in each frame.
        let label = SharedString::from(sat.label());
        let run = TextRun {
            len: label.len(),
            font: font.clone(),
            color: colors.label,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(label, px(LABEL_SIZE), &[run], None);
        let line_height = px(LABEL_SIZE * 1.3);
        let origin = point(at.x + px(DOT_RADIUS + 2.), at.y - line_height / 2.);
        line.paint(origin, line_height, TextAlign::Left, None, window, cx)
            .ok();
    }
}
