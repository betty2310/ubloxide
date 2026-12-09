//! Where the epochs of a recorded `.ubx` file start, for replay.

use std::ops::Range;

use crate::frame::{Frame, FrameReader, FramerStats};
use crate::state::ReceiverState;
use crate::time::StreamTime;
use crate::time_index::TimeIndex;
use crate::ubx::MessageKey;

/// A longer step between two NAV-PVT is a jump of the receiver's time, not
/// the time between two epochs.
const MAX_EPOCH_STEP_MS: i64 = 10_000;

/// The start of one navigation epoch in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Epoch {
    pub offset: u64,
    pub time: StreamTime,
}

/// The epochs of one recording.
///
/// An epoch starts at each NAV-PVT and holds the bytes after it until the
/// next NAV-PVT. Bytes before the first NAV-PVT, such as the configuration
/// dump at the start of a file, form their own first epoch.
///
/// The index holds 16 bytes for each epoch, not the frames, so a file of
/// many hours stays small in memory.
#[derive(Clone, Debug, Default)]
pub struct ReplayIndex {
    epochs: Vec<Epoch>,
    /// The file length in bytes.
    pub len: u64,
    pub ubx_frames: u64,
    pub stats: FramerStats,
}

impl ReplayIndex {
    /// Indexes a recording that is in memory. See [`IndexBuilder`] for a
    /// file that is read in chunks.
    pub fn scan(bytes: &[u8], times: Option<&TimeIndex>) -> Self {
        let mut builder = IndexBuilder::default();
        builder.push(bytes);
        builder.finish(times)
    }

    pub fn epochs(&self) -> &[Epoch] {
        &self.epochs
    }

    /// The bytes of epoch `ix` in the file.
    pub fn byte_range(&self, ix: usize) -> Range<u64> {
        let end = self.epochs.get(ix + 1).map_or(self.len, |next| next.offset);
        self.epochs[ix].offset..end
    }

    pub fn start(&self) -> StreamTime {
        self.epochs
            .first()
            .map_or(StreamTime::ZERO, |epoch| epoch.time)
    }

    pub fn end(&self) -> StreamTime {
        self.epochs
            .last()
            .map_or(StreamTime::ZERO, |epoch| epoch.time)
    }

    /// The first epoch at or after `time`; the epoch count when all epochs
    /// are before it.
    pub fn epoch_at(&self, time: StreamTime) -> usize {
        self.epochs.partition_point(|epoch| epoch.time < time)
    }
}

/// The state of a replay at the start of an epoch. A seek back continues
/// from the nearest checkpoint before its target instead of from the start
/// of the file.
#[derive(Clone, Debug)]
pub struct Checkpoint {
    /// The epoch to read next.
    pub epoch: usize,
    /// Where that epoch starts in the file. The framer starts there.
    pub offset: u64,
    /// The time of the last bytes before the checkpoint.
    pub time: StreamTime,
    pub state: ReceiverState,
    pub framer: FramerStats,
}

/// Builds a [`ReplayIndex`] from a file read in chunks.
#[derive(Debug, Default)]
pub struct IndexBuilder {
    reader: FrameReader,
    /// Epoch starts with the time from NAV-PVT `iTOW`, in milliseconds since
    /// the first NAV-PVT.
    epochs: Vec<Epoch>,
    last_itow: Option<u32>,
    /// The newest step between two NAV-PVT that was not a time jump.
    usual_step_ms: i64,
    elapsed_ms: i64,
    ubx_frames: u64,
    len: u64,
}

impl IndexBuilder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.len += bytes.len() as u64;
        let mut reader = std::mem::take(&mut self.reader);
        reader.push(bytes, |frame| self.on_frame(&frame));
        self.reader = reader;
    }

    fn on_frame(&mut self, frame: &Frame) {
        let Some(key) = frame.ubx_key() else {
            return;
        };
        self.ubx_frames += 1;
        let itow = frame
            .payload()
            .first_chunk()
            .map(|bytes| u32::from_le_bytes(*bytes));
        if let (MessageKey::NAV_PVT, Some(itow)) = (key, itow) {
            if let Some(last) = self.last_itow {
                let step = i64::from(itow) - i64::from(last);
                // The receiver's time jumps when it first gets the time
                // from the satellites, at the end of a GPS week, and
                // under a spoofing attack. The stream clock must not
                // jump with it, so such an epoch counts as a usual one.
                if (0..=MAX_EPOCH_STEP_MS).contains(&step) {
                    self.usual_step_ms = step;
                }
                self.elapsed_ms += self.usual_step_ms;
            }
            self.last_itow = Some(itow);
            self.epochs.push(Epoch {
                offset: frame.offset,
                time: StreamTime(self.elapsed_ms),
            });
        }
    }

    /// `times` is the recording's side file, when it has one. Without it,
    /// the epoch times start at 0 and follow the receiver's `iTOW`.
    pub fn finish(mut self, times: Option<&TimeIndex>) -> ReplayIndex {
        let mut reader = std::mem::take(&mut self.reader);
        reader.finish(|frame| self.on_frame(&frame));
        self.reader = reader;
        if self.len > 0 && self.epochs.first().is_none_or(|first| first.offset > 0) {
            let time = self
                .epochs
                .first()
                .map_or(StreamTime::ZERO, |first| first.time);
            self.epochs.insert(0, Epoch { offset: 0, time });
        }
        if let Some(times) = times {
            // The computer's clock can step back during a recording, such
            // as after a time sync. The replay and the charts need a clock
            // that never goes back, so such epochs keep the latest time.
            let mut latest = StreamTime(i64::MIN);
            for epoch in &mut self.epochs {
                latest = latest.max(times.time_at(epoch.offset).unwrap_or(epoch.time));
                epoch.time = latest;
            }
        }
        ReplayIndex {
            epochs: self.epochs,
            len: self.len,
            ubx_frames: self.ubx_frames,
            stats: self.reader.stats,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msg::{self, FixType, Gnss};
    use crate::state::{FrameCx, ReceiverState};
    use crate::time_index::{IndexEntry, MAGIC};

    // rx2 of run1 in betty2310/aoa-direction: 5 minutes of ZED-F9P output at
    // 1 Hz, GPS L1 from an SDR in a shielded box. Expected values come from a
    // separate Python decoder, not from this crate.
    const RX2: &[u8] = include_bytes!("../../../testdata/run1/rx2_usbmodem21301.ubx");

    fn state_after(index: &ReplayIndex, epochs: usize) -> ReceiverState {
        let mut state = ReceiverState::default();
        let mut reader = FrameReader::default();
        for (ix, epoch) in index.epochs().iter().enumerate().take(epochs) {
            let range = index.byte_range(ix);
            reader.push(&RX2[range.start as usize..range.end as usize], |frame| {
                let msg = msg::decode(&frame);
                state.apply(&FrameCx {
                    time: epoch.time,
                    frame: &frame,
                    msg: &msg,
                });
            });
        }
        state
    }

    #[test]
    fn splits_recording_into_one_epoch_per_nav_pvt() {
        let index = ReplayIndex::scan(RX2, None);
        assert_eq!(index.ubx_frames, 2438);
        // 346 NAV-PVT epochs plus the bytes before the first NAV-PVT.
        assert_eq!(index.epochs().len(), 347);
        assert_eq!(index.len, RX2.len() as u64);
        assert_eq!(index.byte_range(346).end, RX2.len() as u64);

        // 346 epochs at 1 Hz, so 345 s from the first to the last.
        assert_eq!(
            (index.start(), index.end()),
            (StreamTime(0), StreamTime(345_000))
        );
        assert_eq!(index.epoch_at(StreamTime(0)), 0);
        assert_eq!(index.epoch_at(StreamTime(1)), 2);
        assert_eq!(index.epoch_at(StreamTime(999_999)), 347);
    }

    #[test]
    fn takes_epoch_times_from_the_side_file() {
        let chunk_times = [(0u64, 1_796_000_000_000i64), (100_000, 1_796_000_100_000)];
        let mut file = MAGIC.to_vec();
        for (offset, time) in chunk_times {
            file.extend_from_slice(
                &IndexEntry {
                    time: StreamTime(time),
                    offset,
                }
                .encode(),
            );
        }
        let times = TimeIndex::decode(&file).unwrap();

        let index = ReplayIndex::scan(RX2, Some(&times));
        assert_eq!(index.start(), StreamTime(1_796_000_000_000));
        assert_eq!(index.end(), StreamTime(1_796_000_100_000));
        let first_late = index
            .epochs()
            .iter()
            .find(|epoch| epoch.offset >= 100_000)
            .unwrap();
        assert_eq!(first_late.time, StreamTime(1_796_000_100_000));
    }

    #[test]
    fn epoch_times_never_go_back_when_the_recording_clock_did() {
        // The computer's clock stepped back 5 s after 100 000 bytes. It was
        // past the old time again after 200 000 bytes.
        let start = 1_796_000_000_000i64;
        let chunk_times = [
            (0u64, start),
            (50_000, start + 60_000),
            (100_000, start + 55_000),
            (200_000, start + 62_000),
        ];
        let mut file = MAGIC.to_vec();
        for (offset, time) in chunk_times {
            file.extend_from_slice(
                &IndexEntry {
                    time: StreamTime(time),
                    offset,
                }
                .encode(),
            );
        }
        let times = TimeIndex::decode(&file).unwrap();

        let index = ReplayIndex::scan(RX2, Some(&times));
        let time_at = |offset: u64| {
            let epoch = index.epochs().iter().find(|epoch| epoch.offset >= offset);
            epoch.unwrap().time.millis() - start
        };
        assert_eq!(time_at(50_000), 60_000);
        assert_eq!(time_at(100_000), 60_000, "the step back is held");
        assert_eq!(time_at(200_000), 62_000);
        assert_eq!(index.end(), StreamTime(start + 62_000));
    }

    #[test]
    fn playback_shows_the_fix_in_the_middle_and_the_lost_fix_at_the_end() {
        let index = ReplayIndex::scan(RX2, None);

        // The epoch of the 200th NAV-PVT.
        let pvt = state_after(&index, 201).pvt.pvt.unwrap();
        assert_eq!(pvt.fix_type, FixType::Fix3D);
        assert_eq!(pvt.num_sv, 5);
        assert!((pvt.lat_deg - 21.004_502_4).abs() < 1e-9);

        let state = state_after(&index, index.epochs().len());
        let pvt = state.pvt.pvt.as_ref().unwrap();
        assert_eq!(pvt.fix_type, FixType::NoFix);
        assert_eq!(pvt.utc, (2026, 12, 7, 0, 5, 6));
        assert!((pvt.lat_deg - 21.004_564_0).abs() < 1e-9);
        assert!((pvt.lon_deg - 105.846_457_5).abs() < 1e-9);

        let satellites = &state.sky.satellites;
        assert_eq!(satellites.len(), 13);
        let g2 = &satellites[0];
        assert_eq!((g2.gnss, g2.sv_id, g2.cno_dbhz), (Gnss::Gps, 2, 11));
        assert_eq!((g2.elevation_deg, g2.azimuth_deg), (Some(12), 298));
        // QZSS 1 reports elevation -91, which means unknown.
        assert_eq!(satellites[12].label(), "J1");
        assert_eq!(satellites[12].elevation_deg, None);

        assert_eq!(state.messages.get("NAV-PVT").unwrap().count, 346);
        assert_eq!(state.health.ubx_frames, 2438);
        assert_eq!(state.series.h_acc_m.len(), 346);
    }
}
