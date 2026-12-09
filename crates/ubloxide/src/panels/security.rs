//! Jamming and spoofing state. Owner: the security slice.
//!
//! Stub: shows which security messages arrived. SEC-SIG and SEC-SIGLOG have
//! no layout yet, so this shows their raw bytes and a warning, which is
//! also what the finished panel must do for an unknown version.

use gnss_core::msg::{SecSig, SecSigLog};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::format::hex;
use crate::widgets::layout::{heading, mono, panel_body, placeholder};

const RAW_BYTES_SHOWN: usize = 48;

pub struct SecurityPanel {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl SecurityPanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }
}

impl Render for SecurityPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let security = &snapshot.state.security;
        let warning = cx.theme().warning;

        let unsupported = |name: &str, version: u8, raw: &[u8]| {
            div()
                .child(div().text_sm().text_color(warning).child(format!(
                    "{name} version {version} has no decoder. The raw payload is shown."
                )))
                .child(mono(hex(raw, RAW_BYTES_SHOWN), cx))
        };
        let sec_sig = match &security.sec_sig {
            Some(SecSig::Unsupported { version, raw }) => unsupported("SEC-SIG", *version, raw),
            None => placeholder("No SEC-SIG message yet.", cx),
        };
        let sec_siglog = match &security.sec_siglog {
            Some(SecSigLog::Unsupported { version, raw }) => {
                unsupported("SEC-SIGLOG", *version, raw)
            }
            None => placeholder("No SEC-SIGLOG message yet.", cx),
        };
        let arrived = |message: bool| if message { "arrived" } else { "not yet" };
        let others = format!(
            "NAV-STATUS: {}. MON-RF: {}.",
            arrived(security.nav_status.is_some()),
            arrived(security.mon_rf.is_some())
        );

        panel_body()
            .child(heading("Jamming and spoofing state (SEC-SIG)", cx))
            .child(sec_sig)
            .child(heading("Security event log (SEC-SIGLOG)", cx))
            .child(sec_siglog)
            .child(heading("Spoofing flag and RF bands", cx))
            .child(placeholder(others, cx))
    }
}
