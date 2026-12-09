//! Values over time. Owner: the time charts slice.
//!
//! Stub: draws the horizontal accuracy as columns on a log scale, newest at
//! the right, with no axes.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::layout::{heading, panel_body, placeholder};

/// The newest samples that the chart shows.
const POINTS: usize = 600;
/// The chart goes from 1 mm to 10 000 km on a log scale. RTK gives
/// centimeters, and a receiver with no fix reports thousands of kilometers.
const LOG10_BOTTOM_M: f32 = -3.0;
const LOG10_TOP_M: f32 = 7.0;

pub struct ChartsPanel {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl ChartsPanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }
}

impl Render for ChartsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let series = &snapshot.state.series.h_acc_m;
        let Some(newest) = series.last() else {
            return panel_body().child(placeholder("No NAV-PVT message yet.", cx));
        };
        // Newest first, as the chart draws from the right.
        let values: Vec<f32> = series.iter().rev().take(POINTS).map(|s| s.value).collect();
        let color = cx.theme().primary;
        let title = format!(
            "Horizontal accuracy (NAV-PVT hAcc), log scale from 1 mm to 10 000 km: {:.3} m now",
            newest.value
        );

        panel_body().child(heading(title, cx)).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| paint_columns(bounds, &values, color, window),
            )
            .w_full()
            .h(px(220.)),
        )
    }
}

fn paint_columns(bounds: Bounds<Pixels>, newest_first: &[f32], color: Hsla, window: &mut Window) {
    let step = bounds.size.width / POINTS as f32;
    let right = bounds.origin.x + bounds.size.width;
    let bottom = bounds.origin.y + bounds.size.height;
    for (ix, value) in newest_first.iter().enumerate() {
        let height = bounds.size.height * log_fraction(*value);
        let origin = point(right - step * (ix + 1) as f32, bottom - height);
        window.paint_quad(fill(Bounds::new(origin, size(step, height)), color));
    }
}

/// Where a value in meters is on the log scale: 0 at the bottom, 1 at the top.
fn log_fraction(meters: f32) -> f32 {
    let log10 = meters.max(f32::MIN_POSITIVE).log10();
    ((log10 - LOG10_BOTTOM_M) / (LOG10_TOP_M - LOG10_BOTTOM_M)).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::log_fraction;

    #[test]
    fn puts_each_factor_of_ten_one_tenth_higher() {
        let near = |actual: f32, expected: f32| (actual - expected).abs() < 1e-5;
        assert!(near(log_fraction(0.001), 0.0));
        assert!(near(log_fraction(0.01), 0.1));
        assert!(near(log_fraction(1.0), 0.3));
        assert!(near(log_fraction(1000.0), 0.6));
        // Out of range, and the 0 of a message with no value.
        assert_eq!(log_fraction(1e9), 1.0);
        assert_eq!(log_fraction(0.0), 0.0);
    }
}
