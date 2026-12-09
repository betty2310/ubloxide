//! The signals of the newest NAV-SIG, for the C/N0 bars. Owner: the sky and
//! signals slice.

use super::FrameCx;
use crate::msg::{Message, NavSig};

#[derive(Clone, Debug, Default)]
pub struct SignalStore {
    pub latest: Option<NavSig>,
}

impl SignalStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        if let Message::NavSig(sig) = cx.msg {
            self.latest = Some(sig.clone());
        }
    }
}
