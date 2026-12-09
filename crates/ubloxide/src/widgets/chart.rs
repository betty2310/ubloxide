//! A chart of values over time, in the colors of the theme: lines with the
//! newest value at the right, a grid at the ticks of the value axis, and the
//! time before the newest value below.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::paint::{Anchor, Label, circle, line};

/// Room for the value labels at the left and the time labels below.
const LEFT: f32 = 58.;
const BOTTOM: f32 = 22.;
const TOP: f32 = 8.;
const RIGHT: f32 = 14.;
/// Time steps that read well, in seconds.
const TIME_STEPS: [f64; 12] = [
    1., 2., 5., 10., 15., 30., 60., 120., 300., 600., 1800., 3600.,
];

/// How values map to the height of the chart.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    Linear {
        min: f32,
        max: f32,
    },
    /// For values over many factors of ten, such as an accuracy that goes
    /// from centimeters with RTK to kilometers with no fix. `min` > 0.
    Log10 {
        min: f32,
        max: f32,
    },
}

impl Scale {
    /// Where a value is: 0 at the bottom, 1 at the top. None for a value
    /// outside the scale or not a number, which the chart draws as a gap.
    pub fn fraction(self, value: f32) -> Option<f32> {
        let fraction = match self {
            Self::Linear { min, max } => (value - min) / (max - min),
            Self::Log10 { min, max } => (value.log10() - min.log10()) / (max.log10() - min.log10()),
        };
        (0. ..=1.).contains(&fraction).then_some(fraction)
    }
}

/// One line.
#[derive(Clone, Debug)]
pub struct ChartSeries {
    pub color: Hsla,
    /// (time in seconds, value), oldest first. The time can count from any
    /// start; the chart shows it as the time before the newest point.
    pub points: Vec<(f64, f32)>,
}

#[derive(Clone, Debug)]
pub struct TimeChart {
    pub series: Vec<ChartSeries>,
    pub scale: Scale,
    /// The values that get a grid line, with their labels, such as
    /// `(1.0, "1 m")`.
    pub ticks: Vec<(f32, SharedString)>,
    /// How many seconds the chart shows.
    pub span_s: f64,
}

#[derive(Clone)]
struct Style {
    grid: Hsla,
    axis: Hsla,
    label: Hsla,
    background: Hsla,
    family: SharedString,
}

/// The chart. Give it a height, or put it in a parent with a size.
pub fn time_chart(chart: TimeChart, cx: &App) -> Canvas<()> {
    let theme = cx.theme();
    let style = Style {
        grid: theme.chart_grid,
        axis: theme.border,
        label: theme.muted_foreground,
        background: theme.background,
        family: theme.mono_font_family.clone(),
    };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| paint(bounds, &chart, &style, window, cx),
    )
}

fn paint(
    bounds: Bounds<Pixels>,
    chart: &TimeChart,
    style: &Style,
    window: &mut Window,
    cx: &mut App,
) {
    let left = bounds.origin.x + px(LEFT);
    let right = bounds.origin.x + bounds.size.width - px(RIGHT);
    let top = bounds.origin.y + px(TOP);
    let bottom = bounds.origin.y + bounds.size.height - px(BOTTOM);
    if right - left < px(40.) || bottom - top < px(30.) {
        return;
    }
    let label = |text: String| Label {
        text: text.into(),
        size: px(11.),
        color: style.label,
        family: style.family.clone(),
        weight: FontWeight::NORMAL,
    };
    let y_of = |fraction: f32| bottom - (bottom - top) * fraction;

    for (value, text) in &chart.ticks {
        let Some(fraction) = chart.scale.fraction(*value) else {
            continue;
        };
        let y = y_of(fraction);
        line(point(left, y), point(right, y), style.grid, window);
        label(text.to_string()).paint(point(left - px(8.), y), Anchor::Right, window, cx);
    }
    line(
        point(left, bottom),
        point(right, bottom),
        style.axis,
        window,
    );

    let newest = chart
        .series
        .iter()
        .filter_map(|series| series.points.last().map(|(time, _)| *time))
        .fold(f64::MIN, f64::max);
    let span = chart.span_s.max(1.);
    let x_of = |time: f64| right - (right - left) * ((newest - time) / span) as f32;

    let step = time_step(span);
    let mut ago = 0.;
    while ago <= span {
        let x = x_of(newest - ago);
        label(time_label(ago)).paint(point(x, bottom + px(12.)), Anchor::Center, window, cx);
        ago += step;
    }

    for series in &chart.series {
        let mut path: Option<PathBuilder> = None;
        let mut last = None;
        for &(time, value) in &series.points {
            let place = (newest - time <= span)
                .then(|| chart.scale.fraction(value))
                .flatten()
                .map(|fraction| point(x_of(time), y_of(fraction)));
            match (place, path.as_mut()) {
                (Some(at), Some(path)) => path.line_to(at),
                (Some(at), None) => {
                    let mut builder = PathBuilder::stroke(px(1.5));
                    builder.move_to(at);
                    path = Some(builder);
                }
                // A gap ends the line. A new one starts after it.
                (None, _) => paint_path(path.take(), series.color, window),
            }
            last = place;
        }
        paint_path(path, series.color, window);
        if let Some(at) = last {
            circle(at, px(3.5), series.color, style.background, px(1.5), window);
        }
    }
}

fn paint_path(path: Option<PathBuilder>, color: Hsla, window: &mut Window) {
    if let Some(Ok(path)) = path.map(PathBuilder::build) {
        window.paint_path(path, color);
    }
}

/// The smallest step that puts at most 6 time labels on the axis.
fn time_step(span_s: f64) -> f64 {
    TIME_STEPS
        .into_iter()
        .find(|step| span_s / step <= 6.)
        .unwrap_or(3600.)
}

fn time_label(ago_s: f64) -> String {
    match ago_s {
        0. => "now".to_owned(),
        ago if ago < 60. => format!("−{ago:.0} s"),
        ago => format!("−{:.0} min", ago / 60.),
    }
}

#[cfg(test)]
mod tests {
    use super::{Scale, time_step};

    #[test]
    fn puts_each_factor_of_ten_at_the_same_height_on_a_log_scale() {
        let near = |actual: Option<f32>, expected: f32| (actual.unwrap() - expected).abs() < 1e-5;
        let log = Scale::Log10 {
            min: 0.01,
            max: 10_000.,
        };
        assert!(near(log.fraction(0.01), 0.));
        assert!(near(log.fraction(1.), 1. / 3.));
        assert!(near(log.fraction(100.), 2. / 3.));
        assert!(near(log.fraction(10_000.), 1.));
        // Out of the scale, and the 0 of a message with no value, are gaps.
        assert_eq!(log.fraction(4_294_967.), None);
        assert_eq!(log.fraction(0.), None);
        assert_eq!(log.fraction(f32::NAN), None);

        let linear = Scale::Linear {
            min: -10.,
            max: 30.,
        };
        assert!(near(linear.fraction(0.), 0.25));
        assert_eq!(linear.fraction(31.), None);
    }

    #[test]
    fn picks_a_round_time_step_for_at_most_six_labels() {
        assert_eq!(time_step(10.), 2.);
        assert_eq!(time_step(300.), 60.);
        assert_eq!(time_step(600.), 120.);
    }
}
