//! The one clock that orders the frames of a receiver.

/// Milliseconds on the stream clock of one receiver.
///
/// For a live receiver this is the computer's UTC time (Unix milliseconds)
/// when the bytes arrived. For a file it comes from the recording's time
/// index. It is not the time the receiver reports: an attack can make that
/// time jump, and the charts and the replay must keep a steady axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamTime(pub i64);

impl StreamTime {
    pub const ZERO: Self = Self(0);

    pub fn from_millis(ms: i64) -> Self {
        Self(ms)
    }

    pub fn millis(self) -> i64 {
        self.0
    }

    /// Seconds from `earlier` to `self`; negative when `self` is before it.
    pub fn seconds_since(self, earlier: Self) -> f64 {
        (self.0 - earlier.0) as f64 / 1000.0
    }
}
