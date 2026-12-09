//! How well the stream arrives. Owner: the recording health slice, which
//! adds the rates and the transmit buffer use from MON-TXBUF.

use super::FrameCx;
use crate::frame::{FramerStats, Protocol};
use crate::msg::Message;
use crate::time::StreamTime;

#[derive(Clone, Debug, Default)]
pub struct HealthStore {
    /// All bytes received, frames or not.
    pub bytes: u64,
    pub ubx_frames: u64,
    pub nmea_frames: u64,
    pub rtcm_frames: u64,
    /// UBX messages whose decoder rejected the payload.
    pub malformed: u64,
    /// Frames where a decoder or a store panicked. Such a frame is in the
    /// recording, but the views miss it.
    pub panics: u64,
    pub framer: FramerStats,
    pub first_frame: Option<StreamTime>,
    pub last_frame: Option<StreamTime>,
}

impl HealthStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        match cx.frame.protocol {
            Protocol::Ubx(_) => self.ubx_frames += 1,
            Protocol::Nmea => self.nmea_frames += 1,
            Protocol::Rtcm => self.rtcm_frames += 1,
        }
        self.malformed += u64::from(*cx.msg == Message::Malformed);
        self.first_frame.get_or_insert(cx.time);
        self.last_frame = Some(cx.time);
    }

    /// Called by the receiver thread for each chunk of bytes, after the
    /// frames of the chunk went through `apply`.
    pub fn note_chunk(&mut self, len: usize, framer: FramerStats) {
        self.bytes += len as u64;
        self.framer = framer;
    }

    pub fn frames(&self) -> u64 {
        self.ubx_frames + self.nmea_frames + self.rtcm_frames
    }
}
