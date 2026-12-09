//! The latest known state of one receiver, built from its UBX frames.

use crate::nav::{NavPvt, SatInfo};
use crate::ubx::{Frame, MessageKey};

/// How often one message type was seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageStats {
    pub key: MessageKey,
    pub count: u64,
    pub last_payload_len: usize,
}

/// What the views show for one receiver. Live input and file playback both
/// update it through [`ReceiverState::apply`].
#[derive(Clone, Debug, Default)]
pub struct ReceiverState {
    pub pvt: Option<NavPvt>,
    pub satellites: Vec<SatInfo>,
    /// One entry per message type seen, sorted by class and ID.
    pub messages: Vec<MessageStats>,
    pub frame_count: u64,
}

impl ReceiverState {
    pub fn apply(&mut self, frame: &Frame) {
        self.frame_count += 1;
        match self
            .messages
            .binary_search_by_key(&frame.key, |stats| stats.key)
        {
            Ok(ix) => {
                let stats = &mut self.messages[ix];
                stats.count += 1;
                stats.last_payload_len = frame.payload.len();
            }
            Err(ix) => self.messages.insert(
                ix,
                MessageStats {
                    key: frame.key,
                    count: 1,
                    last_payload_len: frame.payload.len(),
                },
            ),
        }

        match frame.key {
            MessageKey::NAV_PVT => {
                if let Some(pvt) = NavPvt::decode(&frame.payload) {
                    self.pvt = Some(pvt);
                }
            }
            MessageKey::NAV_SAT => {
                if let Some(satellites) = SatInfo::decode_nav_sat(&frame.payload) {
                    self.satellites = satellites;
                }
            }
            _ => {}
        }
    }
}
