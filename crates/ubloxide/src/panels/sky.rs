//! The sky plot. Owner: the sky and signals slice.
//!
//! Stub: draws a dot for each satellite of the newest NAV-SAT, with no
//! labels and no colors for each constellation.

use gnss_core::msg::SatInfo;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::layout::{field_table, heading, panel_body, placeholder};
use crate::widgets::polar::sky_position;

const DOT_RADIUS: f32 = 5.0;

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
    used: Hsla,
    unused: Hsla,
}

impl Render for SkyPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let satellites = snapshot.state.sky.satellites.clone();
        if satellites.is_empty() {
            return panel_body().child(placeholder("No NAV-SAT message yet.", cx));
        }
        let theme = cx.theme();
        let colors = SkyColors {
            ring: theme.border,
            used: theme.success,
            unused: theme.muted_foreground,
        };
        let rows = satellites.iter().map(|sat| {
            let elevation = sat
                .elevation_deg
                .map_or("?".to_owned(), |el| el.to_string());
            let used = if sat.used { ", used" } else { "" };
            let place = format!("az {}°, el {elevation}°{used}", sat.azimuth_deg);
            (sat.label().into(), place.into())
        });
        let list = field_table(rows, cx);

        panel_body()
            .flex_row()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| paint_sky(bounds, &satellites, colors, window),
                )
                .flex_1()
                .h_full(),
            )
            .child(
                div()
                    .w(px(380.))
                    .child(heading("Satellites (NAV-SAT)", cx))
                    .child(list),
            )
    }
}

fn paint_sky(
    bounds: Bounds<Pixels>,
    satellites: &[SatInfo],
    colors: SkyColors,
    window: &mut Window,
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
    }
}
