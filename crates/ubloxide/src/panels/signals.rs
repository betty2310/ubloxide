//! C/N0 bars for each signal. Owner: the sky and signals slice.
//!
//! Stub: one bar for each satellite from NAV-SAT. The slice decodes NAV-SIG
//! and draws one bar for each signal (L1, L2, L5).

use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::layout::{heading, panel_body, placeholder};

/// Bar length for each dB-Hz. 55 dB-Hz is a very strong signal.
const PX_PER_DBHZ: f32 = 6.0;

pub struct SignalsPanel {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl SignalsPanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }
}

impl Render for SignalsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let satellites = &snapshot.state.sky.satellites;
        if satellites.is_empty() {
            return panel_body().child(placeholder("No NAV-SAT message yet.", cx));
        }
        let theme = cx.theme();
        let (used, unused) = (theme.success, theme.muted_foreground);
        let bars = satellites.iter().map(|sat| {
            h_flex()
                .gap_2()
                .text_sm()
                .child(div().w(px(40.)).child(sat.label()))
                .child(
                    div()
                        .h(px(10.))
                        .w(px(f32::from(sat.cno_dbhz) * PX_PER_DBHZ))
                        .bg(if sat.used { used } else { unused }),
                )
                .child(format!("{} dB-Hz", sat.cno_dbhz))
        });
        panel_body()
            .child(heading("C/N0 of each satellite (NAV-SAT)", cx))
            .children(bars)
    }
}
