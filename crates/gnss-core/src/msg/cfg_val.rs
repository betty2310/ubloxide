//! UBX-CFG-VALGET (0x06 0x8B): the receiver's answer with configuration keys and values.
//!
//! Stub. The message setup slice adds the typed fields here.

use super::Describe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CfgValGet {
    /// The payload, until this message has typed fields.
    pub raw: Vec<u8>,
}

impl CfgValGet {
    pub fn decode(p: &[u8]) -> Option<Self> {
        Some(Self { raw: p.to_vec() })
    }
}

impl Describe for CfgValGet {}
