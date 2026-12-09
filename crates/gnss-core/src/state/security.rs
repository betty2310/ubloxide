//! Jamming and spoofing state from SEC-SIG, SEC-SIGLOG, NAV-STATUS, and
//! MON-RF. Owner: the security slice.

use super::FrameCx;
use crate::msg::{Message, MonRf, NavStatus, SecSig, SecSigLog};

#[derive(Clone, Debug, Default)]
pub struct SecurityStore {
    pub sec_sig: Option<SecSig>,
    pub sec_siglog: Option<SecSigLog>,
    pub nav_status: Option<NavStatus>,
    pub mon_rf: Option<MonRf>,
}

impl SecurityStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        match cx.msg {
            Message::SecSig(m) => self.sec_sig = Some(m.clone()),
            Message::SecSigLog(m) => self.sec_siglog = Some(m.clone()),
            Message::NavStatus(m) => self.nav_status = Some(m.clone()),
            Message::MonRf(m) => self.mon_rf = Some(m.clone()),
            _ => {}
        }
    }
}
