//! Values over time, for the time charts. Owner: the time charts slice,
//! which adds one series for each chart line (C/N0 of each satellite, AGC,
//! jamming indicator, clock bias and drift).

use super::FrameCx;
use crate::msg::Message;
use crate::ring::Ring;
use crate::time::StreamTime;

/// One hour at 10 Hz. A series of this length is 576 KB.
pub const SERIES_HISTORY: usize = 36_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub time: StreamTime,
    pub value: f32,
}

pub type Series = Ring<Sample>;

#[derive(Clone, Debug)]
pub struct SeriesStore {
    /// Horizontal accuracy from NAV-PVT, in meters.
    pub h_acc_m: Series,
}

impl Default for SeriesStore {
    fn default() -> Self {
        Self {
            h_acc_m: Ring::new(SERIES_HISTORY),
        }
    }
}

impl SeriesStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        if let Message::NavPvt(pvt) = cx.msg {
            self.h_acc_m.push(Sample {
                time: cx.time,
                value: pvt.h_acc_m as f32,
            });
        }
    }
}
