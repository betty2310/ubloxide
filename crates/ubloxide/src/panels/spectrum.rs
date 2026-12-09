//! The spectrum of each RF band, with a waterfall. Owner: the spectrum
//! slice.
//!
//! Stub: counts the MON-SPAN messages.

use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::layout::{field_table, heading, panel_body, placeholder};

pub struct SpectrumPanel {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl SpectrumPanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }
}

impl Render for SpectrumPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let spectrum = &snapshot.state.spectrum;
        let Some(latest) = &spectrum.latest else {
            return panel_body().child(placeholder("No MON-SPAN message yet.", cx));
        };
        let rows = [
            ("Messages".into(), spectrum.updates.to_string().into()),
            (
                "Payload".into(),
                format!("{} bytes", latest.raw.len()).into(),
            ),
        ];
        panel_body()
            .child(heading("Spectrum (MON-SPAN)", cx))
            .child(field_table(rows, cx))
    }
}
