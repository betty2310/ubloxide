//! The newest frames in arrival order, for the packet console. Owner: the
//! message monitor slice.

use super::FrameCx;
use crate::frame::Frame;
use crate::ring::Ring;
use crate::time::StreamTime;

/// How many frames the console can scroll back: about 2 minutes of an F9
/// receiver with all messages on. A packet is 48 bytes plus its frame,
/// which the packet shares and does not copy, so 4 receivers keep about
/// 25 MB. A snapshot copies one pointer for each 256 packets.
pub const PACKET_HISTORY: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub time: StreamTime,
    pub frame: Frame,
}

#[derive(Clone, Debug)]
pub struct PacketStore {
    pub recent: Ring<Packet>,
    /// Frames since the start, with the ones that fell out of `recent`.
    pub total: u64,
}

impl Default for PacketStore {
    fn default() -> Self {
        Self {
            recent: Ring::new(PACKET_HISTORY),
            total: 0,
        }
    }
}

impl PacketStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        self.recent.push(Packet {
            time: cx.time,
            frame: cx.frame.clone(),
        });
        self.total += 1;
    }

    /// The number of the packet at `recent.get(0)`, where the first frame
    /// of the stream is 0. A packet keeps its number when older packets
    /// fall out of the history.
    pub fn first_number(&self) -> u64 {
        self.total - self.recent.len() as u64
    }

    /// The packet with this number, if the history still has it.
    pub fn by_number(&self, number: u64) -> Option<&Packet> {
        let index = number.checked_sub(self.first_number())?;
        self.recent.get(usize::try_from(index).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{FrameReader, Protocol};
    use crate::msg::Message;
    use crate::ubx::{self, MessageKey};

    #[test]
    fn a_packet_keeps_its_number_when_older_packets_fall_out() {
        let mut reader = FrameReader::default();
        let mut frame = None;
        reader.push(&ubx::encode(MessageKey::NAV_PVT, &[]), |f| frame = Some(f));
        let frame = frame.unwrap();

        let mut store = PacketStore::default();
        let extra = 300;
        for ms in 0..(PACKET_HISTORY + extra) as i64 {
            store.apply(&FrameCx {
                time: StreamTime::from_millis(ms),
                frame: &frame,
                msg: &Message::Undecoded,
            });
        }
        assert_eq!(store.recent.len(), PACKET_HISTORY);
        assert_eq!(store.first_number(), extra as u64);
        assert_eq!(store.by_number(extra as u64 - 1), None);
        let packet = store.by_number(extra as u64 + 5).unwrap();
        assert_eq!(packet.time, StreamTime::from_millis(extra as i64 + 5));
        assert_eq!(packet.frame.protocol, Protocol::Ubx(MessageKey::NAV_PVT));
        assert_eq!(store.by_number(store.total), None);
    }
}
