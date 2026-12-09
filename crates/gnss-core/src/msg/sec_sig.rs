//! UBX-SEC-SIG (0x27 0x09): the jamming and spoofing state.
//!
//! The layout depends on the version byte, which is payload byte 0.
//! F9P HPG 1.50 and 1.51 and F9K LAP 1.30 send version 2. F9P HPG L1L5 1.40 sends version 1.
//!
//! Stub. Every version is `Unsupported` until the security slice adds one
//! variant for each layout, with tests on frames built from each interface
//! description.

use super::Describe;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecSig {
    /// A version this decoder does not know. A view shows the raw bytes and
    /// a warning for it, never a guessed value.
    Unsupported { version: u8, raw: Vec<u8> },
}

impl SecSig {
    pub fn decode(p: &[u8]) -> Option<Self> {
        let &version = p.first()?;
        Some(Self::Unsupported {
            version,
            raw: p.to_vec(),
        })
    }
}

impl Describe for SecSig {}
