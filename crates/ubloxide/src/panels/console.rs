//! The packet console: frames in arrival order, in hex. Owner: the message
//! monitor slice.
//!
//! Stub: the newest frames as plain lines. The slice makes it a virtual
//! list that can scroll through the whole history.

use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::format::hex;
use crate::widgets::layout::{heading, mono, panel_body, placeholder};

const LINES: usize = 30;
const BYTES_SHOWN: usize = 24;

pub struct ConsolePanel {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl ConsolePanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }
}

impl Render for ConsolePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let packets = &snapshot.state.packets.recent;
        if packets.is_empty() {
            return panel_body().child(placeholder("No message yet.", cx));
        }
        let lines: Vec<_> = packets
            .iter()
            .rev()
            .take(LINES)
            .map(|packet| {
                let frame = &packet.frame;
                let line = format!(
                    "{:>10.3}  {:<14} {:>5}  {}",
                    packet.time.millis() as f64 / 1000.0,
                    frame.name(),
                    frame.bytes.len(),
                    hex(&frame.bytes, BYTES_SHOWN)
                );
                mono(line, cx)
            })
            .collect();
        panel_body()
            .gap_1()
            .child(heading("Newest first: time (s), type, length, bytes", cx))
            .children(lines)
    }
}
