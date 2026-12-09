//! UBX-NAV-HPPOSLLH (0x01 0x14): the high-precision position.
//!
//! Stub. The PVT slice adds the typed fields here.

use super::Describe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavHpPosLlh {
    /// The payload, until this message has typed fields.
    pub raw: Vec<u8>,
}

impl NavHpPosLlh {
    pub fn decode(p: &[u8]) -> Option<Self> {
        Some(Self { raw: p.to_vec() })
    }
}

impl Describe for NavHpPosLlh {}
