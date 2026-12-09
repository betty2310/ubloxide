//! UBX-MON-RF (0x0A 0x38): AGC, noise, jamming indicator, and antenna state of each RF band.
//!
//! Stub. The security slice adds the typed fields here.

use super::Describe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonRf {
    /// The payload, until this message has typed fields.
    pub raw: Vec<u8>,
}

impl MonRf {
    pub fn decode(p: &[u8]) -> Option<Self> {
        Some(Self { raw: p.to_vec() })
    }
}

impl Describe for MonRf {}
