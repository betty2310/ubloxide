//! Small parts that more than one panel uses. A panel slice adds a file
//! here only for a part that another panel also needs.

pub mod chart;
pub mod format;
pub mod layout;
pub mod paint;
pub mod polar;
// The sky slice calls it from its panel.
#[allow(dead_code)]
pub mod sky_plot;
