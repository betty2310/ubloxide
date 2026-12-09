//! The spectrum of each RF band from MON-SPAN. Owner: the spectrum slice.
//!
//! For each RF block the store keeps the newest spectra as waterfall rows,
//! the max-hold since the band started, and a moving average of the newest
//! [`AVERAGE_ROWS`] spectra. A band starts again when its span, resolution,
//! or center changes, because its bins then are other frequencies.

use std::sync::Arc;

use super::FrameCx;
use crate::msg::Message;
use crate::msg::mon_span::{BINS, SpanBlock, level_db};
use crate::ring::Ring;
use crate::time::StreamTime;

/// Ten minutes at the one message each second that the receiver sends.
pub const WATERFALL_ROWS: usize = 600;
/// The average follows the newest minute, so it shows a change of the
/// noise floor within a minute and still smooths the noise of each bin.
pub const AVERAGE_ROWS: usize = 60;

const _: () = assert!(AVERAGE_ROWS <= WATERFALL_ROWS);

/// One MON-SPAN block as it arrived.
#[derive(Clone, Debug)]
pub struct SpectrumRow {
    /// The number of the MON-SPAN message, from 1.
    pub seq: u64,
    pub time: StreamTime,
    /// Shared, because the waterfall copies each row many times.
    pub block: Arc<SpanBlock>,
}

/// The history of one RF block.
#[derive(Clone, Debug)]
pub struct BandSpectrum {
    /// Oldest first. Never empty.
    pub rows: Ring<SpectrumRow>,
    /// The highest amplitude of each bin since the band started, in 0.25 dB.
    pub max_hold: Arc<[u8; BINS]>,
    /// The sum of the newest `AVERAGE_ROWS` spectra.
    sum: Arc<[u32; BINS]>,
    /// The lowest and highest PGA gain since the band started.
    pub pga_range_db: (u8, u8),
    /// The number of the MON-SPAN message that started the band.
    pub first_seq: u64,
}

impl BandSpectrum {
    fn new(row: SpectrumRow) -> Self {
        let block = &row.block;
        let mut band = Self {
            rows: Ring::new(WATERFALL_ROWS),
            max_hold: Arc::new(block.spectrum),
            sum: Arc::new([0; BINS]),
            pga_range_db: (block.pga_db, block.pga_db),
            first_seq: row.seq,
        };
        band.push(row);
        band
    }

    fn push(&mut self, row: SpectrumRow) {
        let levels = &row.block.spectrum;
        let len = self.rows.len();
        let leaving = (len >= AVERAGE_ROWS)
            .then(|| self.rows.get(len - AVERAGE_ROWS))
            .flatten()
            .map(|old| old.block.spectrum);
        let sum = Arc::make_mut(&mut self.sum);
        for (bin, total) in sum.iter_mut().enumerate() {
            *total += u32::from(levels[bin]);
            if let Some(old) = &leaving {
                *total -= u32::from(old[bin]);
            }
        }
        let max = Arc::make_mut(&mut self.max_hold);
        for (held, &level) in max.iter_mut().zip(levels) {
            *held = (*held).max(level);
        }
        let pga = row.block.pga_db;
        self.pga_range_db = (self.pga_range_db.0.min(pga), self.pga_range_db.1.max(pga));
        self.rows.push(row);
    }

    pub fn latest(&self) -> &SpectrumRow {
        self.rows.last().expect("a band has at least one row")
    }

    /// How many spectra the average holds: `AVERAGE_ROWS`, or fewer in the
    /// first minute.
    pub fn averaged(&self) -> usize {
        self.rows.len().min(AVERAGE_ROWS)
    }

    /// The average amplitude of bin `bin` in dB.
    pub fn average_db(&self, bin: usize) -> f32 {
        self.sum[bin] as f32 / self.averaged() as f32 / 4.0
    }

    pub fn max_hold_db(&self, bin: usize) -> f32 {
        level_db(self.max_hold[bin])
    }
}

#[derive(Clone, Debug, Default)]
pub struct SpectrumStore {
    /// One for each RF block of the newest MON-SPAN, in its order.
    pub bands: Vec<BandSpectrum>,
    /// The version byte of the newest MON-SPAN. Every known firmware sends 0.
    pub version: Option<u8>,
    /// How many MON-SPAN messages arrived.
    pub updates: u64,
}

impl SpectrumStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        let Message::MonSpan(span) = cx.msg else {
            return;
        };
        self.updates += 1;
        self.version = Some(span.version);
        self.bands.truncate(span.blocks.len());
        for (ix, block) in span.blocks.iter().enumerate() {
            let row = SpectrumRow {
                seq: self.updates,
                time: cx.time,
                block: Arc::new(block.clone()),
            };
            match self.bands.get_mut(ix) {
                Some(band) if band.latest().block.same_band(block) => band.push(row),
                Some(band) => *band = BandSpectrum::new(row),
                None => self.bands.push(BandSpectrum::new(row)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Frame, Protocol};
    use crate::msg::MonSpan;

    fn block(center_hz: u32, pga_db: u8, level: impl Fn(usize) -> u8) -> SpanBlock {
        SpanBlock {
            spectrum: std::array::from_fn(level),
            span_hz: 128_000_000,
            res_hz: 500_000,
            center_hz,
            pga_db,
        }
    }

    fn apply(store: &mut SpectrumStore, ms: i64, blocks: Vec<SpanBlock>) {
        let frame = Frame {
            protocol: Protocol::Nmea,
            offset: 0,
            bytes: Vec::new().into(),
        };
        let msg = Message::MonSpan(MonSpan { version: 0, blocks });
        store.apply(&FrameCx {
            time: StreamTime(ms),
            frame: &frame,
            msg: &msg,
        });
    }

    const L1: u32 = 1_583_250_000;
    const L2: u32 = 1_236_000_000;

    #[test]
    fn holds_the_max_and_averages_the_newest_minute() {
        let mut store = SpectrumStore::default();
        // A floor of 100 (25 dB). Message 10 has a jammer of 220 in bin 50.
        for n in 1..=200u64 {
            let jam = n == 10;
            apply(
                &mut store,
                n as i64 * 1000,
                vec![block(
                    L1,
                    50,
                    |bin| if jam && bin == 50 { 220 } else { 100 },
                )],
            );
        }
        let band = &store.bands[0];
        assert_eq!(store.updates, 200);
        assert_eq!(band.rows.len(), 200);
        assert_eq!(band.max_hold_db(50), 55.0);
        assert_eq!(band.max_hold_db(51), 25.0);
        // The jammer left the average 190 messages ago.
        assert_eq!(band.averaged(), AVERAGE_ROWS);
        assert_eq!(band.average_db(50), 25.0);
        let latest = band.latest();
        assert_eq!((latest.seq, latest.time), (200, StreamTime(200_000)));
    }

    #[test]
    fn the_average_counts_only_the_rows_it_has() {
        let mut store = SpectrumStore::default();
        // 4, 8, 12, 16 (1, 2, 3, 4 dB): the mean of 4 rows is 2.5 dB.
        for n in 1..=4u8 {
            apply(&mut store, 0, vec![block(L1, 50, |_| 4 * n)]);
        }
        assert_eq!(store.bands[0].averaged(), 4);
        assert_eq!(store.bands[0].average_db(0), 2.5);

        // Rows 2..=61 are in the window after 61 rows: levels 8 to 244 in
        // steps of 4, a mean of 126 (31.5 dB).
        let mut store = SpectrumStore::default();
        for n in 1..=61u8 {
            apply(&mut store, 0, vec![block(L1, 50, |_| 4 * n)]);
        }
        assert_eq!(store.bands[0].average_db(7), 31.5);
    }

    #[test]
    fn keeps_each_block_apart_and_starts_a_band_again_when_it_moves() {
        let mut store = SpectrumStore::default();
        apply(
            &mut store,
            0,
            vec![block(L1, 54, |_| 120), block(L2, 40, |_| 80)],
        );
        apply(
            &mut store,
            1,
            vec![block(L1, 30, |_| 140), block(L2, 41, |_| 60)],
        );
        assert_eq!(store.bands.len(), 2);
        assert_eq!(store.bands[0].pga_range_db, (30, 54));
        assert_eq!(store.bands[1].max_hold[0], 80);
        assert_eq!(store.bands[1].rows.len(), 2);

        // The receiver moves block 1 from L2 to L5: its old max-hold and
        // rows are other frequencies, so they go.
        apply(
            &mut store,
            2,
            vec![block(L1, 30, |_| 100), block(1_176_450_000, 45, |_| 70)],
        );
        let l5 = &store.bands[1];
        assert_eq!(
            (l5.rows.len(), l5.max_hold[0], l5.pga_range_db),
            (1, 70, (45, 45))
        );
        assert_eq!((l5.first_seq, store.bands[0].first_seq), (3, 1));
        assert_eq!(store.bands[0].rows.len(), 3);
        assert_eq!(store.bands[0].max_hold[0], 140);

        // One block only, as an L1-only configuration sends.
        apply(&mut store, 3, vec![block(L1, 30, |_| 100)]);
        assert_eq!(store.bands.len(), 1);
    }

    // run1 holds no MON-SPAN, so this frame is built from the HPG 1.51
    // interface description: two blocks of 272 bytes after a 4-byte header.
    #[test]
    fn reads_a_framed_mon_span_into_the_receiver_state() {
        use crate::frame::FrameReader;
        use crate::state::ReceiverState;
        use crate::ubx::{MessageKey, encode};

        let mut payload = vec![0, 2, 0, 0];
        for (center, pga) in [(L1, 54u8), (L2, 41)] {
            payload.extend((0..BINS).map(|bin| 100 + (bin % 7) as u8));
            payload.extend(128_000_000u32.to_le_bytes());
            payload.extend(500_000u32.to_le_bytes());
            payload.extend(center.to_le_bytes());
            payload.extend([pga, 0, 0, 0]);
        }
        let bytes = encode(MessageKey::MON_SPAN, &payload);

        let mut state = ReceiverState::default();
        FrameReader::default().push(&bytes, |frame| {
            let msg = crate::msg::decode(&frame);
            state.apply(&FrameCx {
                time: StreamTime(5),
                frame: &frame,
                msg: &msg,
            });
        });
        let spectrum = &state.spectrum;
        assert_eq!((spectrum.updates, spectrum.version), (1, Some(0)));
        let centers: Vec<_> = spectrum
            .bands
            .iter()
            .map(|band| (band.latest().block.center_hz, band.latest().block.pga_db))
            .collect();
        assert_eq!(centers, vec![(L1, 54), (L2, 41)]);
        assert_eq!(spectrum.bands[1].latest().block.spectrum[13], 106);
    }

    #[test]
    fn a_copy_does_not_see_later_spectra() {
        let mut store = SpectrumStore::default();
        apply(&mut store, 0, vec![block(L1, 50, |_| 100)]);
        let copy = store.clone();
        apply(&mut store, 1, vec![block(L1, 50, |_| 200)]);
        assert_eq!(copy.bands[0].max_hold[0], 100);
        assert_eq!(copy.bands[0].rows.len(), 1);
        assert_eq!(store.bands[0].max_hold[0], 200);
    }
}
