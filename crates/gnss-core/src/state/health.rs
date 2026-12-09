//! How well the stream arrives: totals, the data rate, the receiver's
//! transmit buffer from MON-TXBUF, and the frames that start each recording.
//! Owner: the recorder and recording health slice.

use std::sync::Arc;

use super::FrameCx;
use crate::frame::{Frame, FramerStats, Protocol};
use crate::msg::{Message, MonTxBuf};
use crate::time::StreamTime;
use crate::ubx::{self, MessageKey};

/// The rates count the frames of this many whole seconds.
const RATE_SECONDS: i64 = 5;
/// The header keeps at most this many CFG-VALGET answers. The whole F9
/// configuration of one layer fits in about 30 answers of 64 keys.
const MAX_CONFIG_FRAMES: usize = 256;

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
    rate: RateWindow,
    /// The newest MON-TXBUF.
    pub tx_buffer: Option<MonTxBuf>,
    /// MON-TXBUF messages with an error bit: the receiver dropped output.
    pub tx_overflows: u64,
    pub last_tx_overflow: Option<StreamTime>,
    pub header: RecordingHeader,
}

/// Bytes and frames each second, on the stream clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rate {
    pub bytes_per_second: f64,
    pub frames_per_second: f64,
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
        self.rate.add(cx.time, cx.frame.bytes.len() as u64);
        if let Message::MonTxBuf(buf) = cx.msg {
            if buf.overflow() {
                self.tx_overflows += 1;
                self.last_tx_overflow = Some(cx.time);
            }
            self.tx_buffer = Some(buf.clone());
        }
        self.header.note(cx.frame, cx.msg);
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

    /// The rate of frame bytes and frames in the last whole seconds before
    /// `now`. For a live receiver pass the computer time, so the rate falls
    /// to 0 when the data stops; for a replay pass `last_frame`. None until
    /// one whole second has passed.
    pub fn rate_at(&self, now: StreamTime) -> Option<Rate> {
        self.rate.per_second(now, self.first_frame?)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Bucket {
    second: i64,
    bytes: u64,
    frames: u64,
}

/// One bucket for each of the last seconds, plus the second in progress.
#[derive(Clone, Debug, Default)]
struct RateWindow {
    buckets: [Bucket; RATE_SECONDS as usize + 1],
}

impl RateWindow {
    fn add(&mut self, time: StreamTime, bytes: u64) {
        let second = time.millis().div_euclid(1000);
        let len = self.buckets.len() as i64;
        let bucket = &mut self.buckets[second.rem_euclid(len) as usize];
        if bucket.second != second {
            *bucket = Bucket {
                second,
                ..Bucket::default()
            };
        }
        bucket.bytes += bytes;
        bucket.frames += 1;
    }

    fn per_second(&self, now: StreamTime, first: StreamTime) -> Option<Rate> {
        let current = now.millis().div_euclid(1000);
        // The second in progress is not complete, so it does not count.
        let oldest = (current - RATE_SECONDS).max(first.millis().div_euclid(1000));
        if current <= oldest {
            return None;
        }
        // The first second of a stream is only the part after its first
        // frame.
        let from_ms = (oldest * 1000).max(first.millis());
        let seconds = (current * 1000 - from_ms) as f64 / 1000.0;
        let (bytes, frames) = self
            .buckets
            .iter()
            .filter(|bucket| (oldest..current).contains(&bucket.second))
            .fold((0, 0), |(bytes, frames), bucket| {
                (bytes + bucket.bytes, frames + bucket.frames)
            });
        Some(Rate {
            bytes_per_second: bytes as f64 / seconds,
            frames_per_second: frames as f64 / seconds,
        })
    }
}

/// The frames at the start of each recording, so that a file says which
/// receiver made it and how it was configured: the newest MON-VER, then the
/// CFG-VALGET answers the receiver sent on this connection.
///
/// Hook for the connect and message setup slices: this store collects the
/// answers to their polls, so they need no change here. The Identify task
/// fills [`mon_ver`](Self::mon_ver). A task that reads the configuration
/// with CFG-VALGET fills the configuration part. For the full configuration
/// in the file, poll it before the recording starts.
#[derive(Clone, Debug, Default)]
pub struct RecordingHeader {
    pub mon_ver: Option<Arc<[u8]>>,
    /// Whole CFG-VALGET frames, oldest first. A newer answer for the same
    /// layer and first key replaces the older one.
    config: Arc<Vec<Arc<[u8]>>>,
}

impl RecordingHeader {
    fn note(&mut self, frame: &Frame, msg: &Message) {
        match (frame.ubx_key(), msg) {
            (_, Message::MonVer(_)) => self.mon_ver = Some(frame.bytes.clone()),
            (Some(MessageKey::CFG_VALGET), Message::CfgValGet(_)) => {
                let Some(page) = valget_page(&frame.bytes) else {
                    return;
                };
                let config = Arc::make_mut(&mut self.config);
                config.retain(|old| valget_page(old) != Some(page));
                if config.len() == MAX_CONFIG_FRAMES {
                    config.remove(0);
                }
                config.push(frame.bytes.clone());
            }
            _ => {}
        }
    }

    /// The frames in file order: MON-VER, then the configuration.
    pub fn frames(&self) -> impl Iterator<Item = &[u8]> {
        self.mon_ver
            .iter()
            .chain(self.config.iter())
            .map(|frame| &frame[..])
    }

    pub fn config_frames(&self) -> usize {
        self.config.len()
    }
}

/// The layer and first key of a CFG-VALGET answer. An answer has version
/// 1, the layer, a position, and then the keys with their values.
fn valget_page(frame: &[u8]) -> Option<(u8, [u8; 4])> {
    let payload = frame.get(ubx::HEADER_LEN..frame.len() - ubx::CHECKSUM_LEN)?;
    match payload {
        [1, layer, _, _, a, b, c, d, ..] => Some((*layer, [*a, *b, *c, *d])),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::FrameReader;
    use crate::msg;

    fn apply_bytes(store: &mut HealthStore, bytes: &[u8], time: StreamTime) {
        FrameReader::default().push(bytes, |frame| {
            let msg = msg::decode(&frame);
            store.apply(&FrameCx {
                time,
                frame: &frame,
                msg: &msg,
            });
        });
    }

    #[test]
    fn the_rate_counts_only_whole_seconds_of_the_window() {
        let mut store = HealthStore::default();
        let frame = |len: usize| ubx::encode(MessageKey::NAV_PVT, &vec![0; len - 8]);
        let add = |store: &mut HealthStore, times: &[i64]| {
            for &ms in times {
                apply_bytes(store, &frame(100), StreamTime(ms));
            }
        };
        // 100-byte frames: 3 in second 10, from 10.5 s, and 1 in second 11.
        add(&mut store, &[10_500, 10_600, 10_900, 11_000]);
        // In the first second there is no whole second yet. In the third,
        // 4 frames came in the 1.5 s since the first frame.
        assert_eq!(store.rate_at(StreamTime(10_999)), None);
        let rate = store.rate_at(StreamTime(12_000)).unwrap();
        assert_eq!(rate.frames_per_second, 4.0 / 1.5);
        assert_eq!(rate.bytes_per_second, 400.0 / 1.5);

        // 2 frames in second 17, and 1 in second 18, which is in progress.
        add(&mut store, &[17_000, 17_999, 18_200]);
        // Of seconds 13 to 17, only 17 has frames: 200 bytes in 5 s.
        let rate = store.rate_at(StreamTime(18_500)).unwrap();
        assert_eq!((rate.bytes_per_second, rate.frames_per_second), (40.0, 0.4));
        // Long after the data stopped, the rate is 0.
        let rate = store.rate_at(StreamTime(60_000)).unwrap();
        assert_eq!(rate.frames_per_second, 0.0);
    }

    #[test]
    fn counts_transmit_buffer_overflows() {
        let mut store = HealthStore::default();
        let mut payload = [0; 28];
        payload[15] = 75; // USB use
        apply_bytes(
            &mut store,
            &ubx::encode(MessageKey::MON_TXBUF, &payload),
            StreamTime(1000),
        );
        payload[26] = 0x80; // buffer full
        apply_bytes(
            &mut store,
            &ubx::encode(MessageKey::MON_TXBUF, &payload),
            StreamTime(2000),
        );
        assert_eq!(store.tx_overflows, 1);
        assert_eq!(store.last_tx_overflow, Some(StreamTime(2000)));
        assert!(store.tx_buffer.as_ref().unwrap().buffer_full());
        assert_eq!(store.tx_buffer.as_ref().unwrap().usage[3], 75);
    }

    #[test]
    fn the_header_keeps_mon_ver_and_the_newest_answer_of_each_config_page() {
        let mut store = HealthStore::default();
        let mon_ver = ubx::encode(MessageKey::MON_VER, &[b'x'; 40]);
        let valget = |layer: u8, key: u32, value: &[u8]| {
            let mut payload = vec![1, layer, 0, 0];
            payload.extend_from_slice(&key.to_le_bytes());
            payload.extend_from_slice(value);
            ubx::encode(MessageKey::CFG_VALGET, &payload)
        };
        // CFG-MSGOUT-UBX_NAV_PVT_I2C (U1) and CFG-RATE-MEAS (U2).
        let msgout_ram = valget(0, 0x2091_0006, &[0]);
        let rate_ram = valget(0, 0x3021_0001, &[0xE8, 0x03]);
        let msgout_ram_after_change = valget(0, 0x2091_0006, &[1]);
        let msgout_flash = valget(2, 0x2091_0006, &[0]);
        let nav_pvt = ubx::encode(MessageKey::NAV_PVT, &[0; 92]);

        for frame in [
            &msgout_ram,
            &mon_ver,
            &rate_ram,
            &nav_pvt,
            &msgout_ram_after_change,
            &msgout_flash,
        ] {
            apply_bytes(&mut store, frame, StreamTime(0));
        }
        let header: Vec<&[u8]> = store.header.frames().collect();
        assert_eq!(
            header,
            [
                &mon_ver[..],
                &rate_ram,
                &msgout_ram_after_change,
                &msgout_flash
            ]
        );
        assert_eq!(store.header.config_frames(), 3);
    }
}
