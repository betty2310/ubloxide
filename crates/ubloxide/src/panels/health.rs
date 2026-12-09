//! How well the stream arrives and how the recording does. Owner: the
//! recording health slice.
//!
//! Stub: the totals, with no rates and no transmit buffer use.

use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::format::byte_count;
use crate::widgets::layout::{field_table, heading, panel_body};

pub struct HealthPanel {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl HealthPanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }
}

impl Render for HealthPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let health = &snapshot.state.health;
        let recording = match &snapshot.link.recording {
            Some(recording) => {
                format!(
                    "{} in {}",
                    byte_count(recording.bytes),
                    recording.path.display()
                )
            }
            None => "Off".to_owned(),
        };
        let rows: [(&str, String); 9] = [
            ("Received", byte_count(health.bytes)),
            ("UBX messages", health.ubx_frames.to_string()),
            ("NMEA sentences", health.nmea_frames.to_string()),
            ("RTCM messages", health.rtcm_frames.to_string()),
            ("Bad checksums", health.framer.bad_checksums.to_string()),
            (
                "Bytes outside frames",
                health.framer.skipped_bytes.to_string(),
            ),
            ("Malformed messages", health.malformed.to_string()),
            ("Decoder panics", health.panics.to_string()),
            ("Recording", recording),
        ];
        let rows = rows.map(|(name, value)| (name.into(), value.into()));
        panel_body()
            .child(heading("Stream health", cx))
            .child(field_table(rows, cx))
    }
}
