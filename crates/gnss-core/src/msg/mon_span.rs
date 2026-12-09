//! UBX-MON-SPAN (0x0A 0x31): a 256-bin spectrum of each RF band.
//!
//! Stub. The spectrum slice adds the typed fields here.

use super::Describe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonSpan {
    /// The payload, until this message has typed fields.
    pub raw: Vec<u8>,
}

impl MonSpan {
    pub fn decode(p: &[u8]) -> Option<Self> {
        Some(Self { raw: p.to_vec() })
    }
}

impl Describe for MonSpan {}
