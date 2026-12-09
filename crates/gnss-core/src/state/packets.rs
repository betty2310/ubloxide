//! The newest frames in arrival order, for the packet console. Owner: the
//! message monitor slice.

use super::FrameCx;
use crate::frame::Frame;
use crate::ring::Ring;
use crate::time::StreamTime;

/// How many frames the console can scroll back. At 16 bytes plus the frame
/// for each, 4 receivers keep a few megabytes.
pub const PACKET_HISTORY: usize = 4000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub time: StreamTime,
    pub frame: Frame,
}

#[derive(Clone, Debug)]
pub struct PacketStore {
    pub recent: Ring<Packet>,
}

impl Default for PacketStore {
    fn default() -> Self {
        Self {
            recent: Ring::new(PACKET_HISTORY),
        }
    }
}

impl PacketStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        self.recent.push(Packet {
            time: cx.time,
            frame: cx.frame.clone(),
        });
    }
}
