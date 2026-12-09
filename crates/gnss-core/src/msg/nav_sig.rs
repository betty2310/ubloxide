//! UBX-NAV-SIG (0x01 0x43): one entry for each tracked signal, with its C/N0.
//!
//! Stub. The sky and signals slice adds the typed fields here.

use super::Describe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavSig {
    /// The payload, until this message has typed fields.
    pub raw: Vec<u8>,
}

impl NavSig {
    pub fn decode(p: &[u8]) -> Option<Self> {
        Some(Self { raw: p.to_vec() })
    }
}

impl Describe for NavSig {}
