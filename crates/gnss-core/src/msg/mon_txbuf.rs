//! UBX-MON-TXBUF (0x0A 0x08): how full the receiver's transmit buffers are.
//!
//! Stub. The recording health slice adds the typed fields here.

use super::Describe;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonTxBuf {
    /// The payload, until this message has typed fields.
    pub raw: Vec<u8>,
}

impl MonTxBuf {
    pub fn decode(p: &[u8]) -> Option<Self> {
        Some(Self { raw: p.to_vec() })
    }
}

impl Describe for MonTxBuf {}
