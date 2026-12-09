//! UBX-NAV-STATUS (0x01 0x03): the fix status and the spoofing detection state.
//!
//! Stub. The security slice adds the typed fields here.

use super::Describe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavStatus {
    /// The payload, until this message has typed fields.
    pub raw: Vec<u8>,
}

impl NavStatus {
    pub fn decode(p: &[u8]) -> Option<Self> {
        Some(Self { raw: p.to_vec() })
    }
}

impl Describe for NavStatus {}
