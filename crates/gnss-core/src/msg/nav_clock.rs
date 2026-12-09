//! UBX-NAV-CLOCK (0x01 0x22): the clock bias and drift.
//!
//! Stub. The time charts slice adds the typed fields here.

use super::Describe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavClock {
    /// The payload, until this message has typed fields.
    pub raw: Vec<u8>,
}

impl NavClock {
    pub fn decode(p: &[u8]) -> Option<Self> {
        Some(Self { raw: p.to_vec() })
    }
}

impl Describe for NavClock {}
