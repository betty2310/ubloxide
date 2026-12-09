//! UBX-SEC-SIGLOG (0x27 0x10): the log of the last 16 security events.
//!
//! The layout depends on the version byte, which is payload byte 0.
//! HPG 1.51 and LAP 1.30 send version 1. HPG L1L5 1.40 sends version 0, where the
//! detection types 4 and 5 have a different meaning.
//!
//! Stub. Every version is `Unsupported` until the security slice adds one
//! variant for each layout, with tests on frames built from each interface
//! description.

use super::Describe;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecSigLog {
    /// A version this decoder does not know. A view shows the raw bytes and
    /// a warning for it, never a guessed value.
    Unsupported { version: u8, raw: Vec<u8> },
}

impl SecSigLog {
    pub fn decode(p: &[u8]) -> Option<Self> {
        let &version = p.first()?;
        Some(Self::Unsupported {
            version,
            raw: p.to_vec(),
        })
    }
}

impl Describe for SecSigLog {}
