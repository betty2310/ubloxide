//! A recorded `.ubx` file, split into navigation epochs for playback.

use crate::ubx::{Frame, FrameReader, MessageKey};

/// All frames of one recording, grouped by epoch.
///
/// An epoch starts at each NAV-PVT and holds the messages after it until the
/// next NAV-PVT. Frames before the first NAV-PVT, such as the configuration
/// dump at the start of a file, form their own first epoch.
#[derive(Debug, Default)]
pub struct Recording {
    frames: Vec<Frame>,
    epoch_starts: Vec<usize>,
    pub bad_checksums: u64,
}

impl Recording {
    pub fn parse(bytes: &[u8]) -> Self {
        let mut reader = FrameReader::default();
        let mut frames = Vec::new();
        reader.push(bytes, |frame| frames.push(frame));

        let mut epoch_starts: Vec<usize> = frames
            .iter()
            .enumerate()
            .filter(|(_, frame)| frame.key == MessageKey::NAV_PVT)
            .map(|(ix, _)| ix)
            .collect();
        if !frames.is_empty() && epoch_starts.first() != Some(&0) {
            epoch_starts.insert(0, 0);
        }
        Self {
            frames,
            epoch_starts,
            bad_checksums: reader.bad_checksums,
        }
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn epoch_count(&self) -> usize {
        self.epoch_starts.len()
    }

    /// The frames of each epoch, in file order.
    pub fn epochs(&self) -> impl Iterator<Item = &[Frame]> {
        self.epoch_starts.iter().enumerate().map(|(ix, &start)| {
            let end = self
                .epoch_starts
                .get(ix + 1)
                .copied()
                .unwrap_or(self.frames.len());
            &self.frames[start..end]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::{FixType, Gnss};
    use crate::state::ReceiverState;

    // rx2 of run1 in betty2310/aoa-direction: 5 minutes of ZED-F9P output at
    // 1 Hz, GPS L1 from an SDR in a shielded box. Expected values come from a
    // separate Python decoder, not from this crate.
    const RX2: &[u8] = include_bytes!("../../../testdata/run1/rx2_usbmodem21301.ubx");

    fn state_after(recording: &Recording, epochs: usize) -> ReceiverState {
        let mut state = ReceiverState::default();
        for epoch in recording.epochs().take(epochs) {
            epoch.iter().for_each(|frame| state.apply(frame));
        }
        state
    }

    #[test]
    fn splits_recording_into_one_epoch_per_nav_pvt() {
        let recording = Recording::parse(RX2);
        assert_eq!(recording.frame_count(), 2438);
        // 346 NAV-PVT epochs plus the frames before the first NAV-PVT.
        assert_eq!(recording.epoch_count(), 347);
    }

    #[test]
    fn playback_shows_the_fix_in_the_middle_and_the_lost_fix_at_the_end() {
        let recording = Recording::parse(RX2);

        // The epoch of the 200th NAV-PVT.
        let pvt = state_after(&recording, 201).pvt.unwrap();
        assert_eq!(pvt.fix_type, FixType::Fix3D);
        assert_eq!(pvt.num_sv, 5);
        assert!((pvt.lat_deg - 21.004_502_4).abs() < 1e-9);

        let state = state_after(&recording, recording.epoch_count());
        let pvt = state.pvt.unwrap();
        assert_eq!(pvt.fix_type, FixType::NoFix);
        assert_eq!(pvt.utc, (2026, 12, 7, 0, 5, 6));
        assert!((pvt.lat_deg - 21.004_564_0).abs() < 1e-9);
        assert!((pvt.lon_deg - 105.846_457_5).abs() < 1e-9);

        assert_eq!(state.satellites.len(), 13);
        let g2 = &state.satellites[0];
        assert_eq!((g2.gnss, g2.sv_id, g2.cno_dbhz), (Gnss::Gps, 2, 11));
        assert_eq!((g2.elevation_deg, g2.azimuth_deg), (Some(12), 298));
        // QZSS 1 reports elevation -91, which means unknown.
        assert_eq!(state.satellites[12].label(), "J1");
        assert_eq!(state.satellites[12].elevation_deg, None);

        let pvt_stats = state
            .messages
            .iter()
            .find(|m| m.key == MessageKey::NAV_PVT)
            .unwrap();
        assert_eq!(pvt_stats.count, 346);
    }
}
