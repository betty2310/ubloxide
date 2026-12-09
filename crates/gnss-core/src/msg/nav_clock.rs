//! UBX-NAV-CLOCK (0x01 0x22): the clock bias and drift of the receiver.

use super::bytes::{i32_at, u32_at};
use super::{Describe, Field};

/// The receiver sends this `tAcc` before it has a time solution.
const NO_TIME_ACCURACY: u32 = u32::MAX;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavClock {
    pub itow_ms: u32,
    /// Clock bias in nanoseconds.
    pub bias_ns: i32,
    /// Clock drift in nanoseconds per second.
    pub drift_ns_per_s: i32,
    /// Time accuracy estimate in nanoseconds.
    pub t_acc_ns: u32,
    /// Frequency accuracy estimate in picoseconds per second.
    pub f_acc_ps_per_s: u32,
}

impl NavClock {
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < 20 {
            return None;
        }
        Some(Self {
            itow_ms: u32_at(p, 0),
            bias_ns: i32_at(p, 4),
            drift_ns_per_s: i32_at(p, 8),
            t_acc_ns: u32_at(p, 12),
            f_acc_ps_per_s: u32_at(p, 16),
        })
    }

    /// The receiver has a clock solution. Before it has one, it sends a bias
    /// and drift of exactly 0, which a chart must not show as a real value.
    /// The tAcc of such a message is 0xFFFFFFFF or a large estimate, such as
    /// 20 ms in run1, so tAcc alone does not tell.
    pub fn is_valid(&self) -> bool {
        self.t_acc_ns != NO_TIME_ACCURACY && (self.bias_ns, self.drift_ns_per_s) != (0, 0)
    }
}

impl Describe for NavClock {
    fn fields(&self) -> Vec<Field> {
        vec![
            Field::new("iTOW", format!("{} ms", self.itow_ms)),
            Field::new("clkB", format!("{} ns", self.bias_ns)),
            Field::new("clkD", format!("{} ns/s", self.drift_ns_per_s)),
            Field::new("tAcc", format!("{} ns", self.t_acc_ns)),
            Field::new("fAcc", format!("{} ps/s", self.f_acc_ps_per_s)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The last NAV-CLOCK of run1 rx3, read with a separate Python decoder:
    // iTOW 86724000, clkB -574078 ns, clkD 1128 ns/s, tAcc 74, fAcc 43119.
    #[test]
    fn reads_a_negative_bias_and_the_accuracies() {
        let mut p = Vec::new();
        p.extend(86_724_000u32.to_le_bytes());
        p.extend((-574_078i32).to_le_bytes());
        p.extend(1_128i32.to_le_bytes());
        p.extend(74u32.to_le_bytes());
        p.extend(43_119u32.to_le_bytes());
        let clock = NavClock::decode(&p).unwrap();
        assert_eq!(
            clock,
            NavClock {
                itow_ms: 86_724_000,
                bias_ns: -574_078,
                drift_ns_per_s: 1_128,
                t_acc_ns: 74,
                f_acc_ps_per_s: 43_119,
            }
        );
        assert!(clock.is_valid());
        assert_eq!(NavClock::decode(&p[..19]), None);

        // The first NAV-CLOCK after a start: no time solution yet.
        p[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!NavClock::decode(&p).unwrap().is_valid());
        // Later, before the first fix: tAcc 20 ms, but bias and drift 0.
        p[4..16].copy_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0x36, 0x2d, 0x31, 0x01]);
        assert!(!NavClock::decode(&p).unwrap().is_valid());
        // A bias of 0 with a drift is a real value.
        p[8] = 1;
        assert!(NavClock::decode(&p).unwrap().is_valid());
    }
}
