//! Values over time. Owner: the time charts slice.
//!
//! Stub: the horizontal accuracy on a log scale, drawn with the shared
//! chart widget. The slice adds the other series.

use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::theme::palette;
use crate::widgets::chart::{ChartSeries, Scale, TimeChart, time_chart};
use crate::widgets::layout::{heading, panel_body, placeholder};

/// The time that the chart shows.
const SPAN_S: f64 = 300.;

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
        let (Some(first), Some(newest)) = (series.iter().next(), series.last()) else {
            return panel_body().child(placeholder("No NAV-PVT message yet.", cx));
        };
        let points = series
            .iter()
            .map(|sample| (sample.time.seconds_since(first.time), sample.value))
            .collect();
        // RTK gives centimeters, and a receiver with no fix reports
        // thousands of kilometers, which the chart leaves out as a gap.
        let chart = TimeChart {
            series: vec![ChartSeries {
                color: palette(cx).series[0],
                points,
            }],
            scale: Scale::Log10 {
                min: 0.01,
                max: 10_000.,
            },
            ticks: [
                (0.01, "1 cm"),
                (0.1, "10 cm"),
                (1., "1 m"),
                (10., "10 m"),
                (100., "100 m"),
                (1000., "1 km"),
            ]
            .map(|(value, label)| (value, label.into()))
            .to_vec(),
            span_s: SPAN_S,
        };
        let title = format!(
            "Horizontal accuracy (NAV-PVT hAcc): {:.3} m now",
            newest.value
        );
        panel_body()
            .child(heading(title, cx))
            .child(time_chart(chart, cx).w_full().h(px(280.)))
    }
}
