//! UBX-MON-SPAN (0x0A 0x31): a 256-bin spectrum of each RF band.
//!
//! The ZED-F9P sends it from HPG 1.13 and the ZED-F9K from LAP 1.30, once
//! per second when it is on. The amplitude is for comparison, not an
//! absolute level, and it does not include the PGA gain.

use super::bytes::u32_at;
use super::{Describe, Field};

/// The number of amplitude points in each block.
pub const BINS: usize = 256;

const HEADER: usize = 4;
const BLOCK: usize = 272;

/// The spectrum of one RF band.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpanBlock {
    /// The amplitude of each bin in 0.25 dB, lowest frequency first.
    pub spectrum: [u8; BINS],
    pub span_hz: u32,
    /// The width of one bin.
    pub res_hz: u32,
    pub center_hz: u32,
    /// The gain of the programmable amplifier. It drops when strong RF
    /// enters the band, such as a jammer.
    pub pga_db: u8,
}

impl SpanBlock {
    /// The amplitude of bin `bin` in dB.
    pub fn level_db(&self, bin: usize) -> f32 {
        level_db(self.spectrum[bin])
    }

    /// The center frequency of bin `bin`. HPG 1.30 and later give
    /// `center + span * (i - 127) / 256`; HPG 1.13 gave `i - 128`, which is
    /// one bin lower.
    pub fn bin_hz(&self, bin: usize) -> f64 {
        f64::from(self.center_hz) + f64::from(self.span_hz) * (bin as f64 - 127.0) / BINS as f64
    }

    /// The GNSS band that the center frequency is in. The second block of
    /// an F9P covers L2 with E5b and B2I, so "L2" is 1200 to 1300 MHz.
    pub fn band(&self) -> &'static str {
        match self.center_hz / 1_000_000 {
            1_500..=1_650 => "L1",
            1_200..=1_300 => "L2",
            1_150..=1_199 => "L5",
            _ => "RF",
        }
    }

    /// The bin with the highest amplitude. The first one wins a tie.
    pub fn peak_bin(&self) -> usize {
        let max = self.spectrum.iter().copied().max().unwrap_or(0);
        self.spectrum.iter().position(|&v| v == max).unwrap_or(0)
    }

    /// The same span, resolution, and center, so the bins of two blocks
    /// can be compared.
    pub fn same_band(&self, other: &Self) -> bool {
        (self.span_hz, self.res_hz, self.center_hz)
            == (other.span_hz, other.res_hz, other.center_hz)
    }
}

/// A raw amplitude of 0.25 dB units in dB.
pub fn level_db(raw: u8) -> f32 {
    f32::from(raw) / 4.0
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonSpan {
    /// 0 for every firmware that the interface descriptions list.
    pub version: u8,
    /// Block 0 is L1. A dual-band receiver adds L2 or L5.
    pub blocks: Vec<SpanBlock>,
}

impl MonSpan {
    pub fn decode(p: &[u8]) -> Option<Self> {
        let count = usize::from(*p.get(1)?);
        if p.len() < HEADER + count * BLOCK {
            return None;
        }
        let blocks = p[HEADER..HEADER + count * BLOCK]
            .as_chunks::<BLOCK>()
            .0
            .iter()
            .map(|b| SpanBlock {
                spectrum: b[..BINS].try_into().expect("a block has 256 bins"),
                span_hz: u32_at(b, 256),
                res_hz: u32_at(b, 260),
                center_hz: u32_at(b, 264),
                pga_db: b[268],
            })
            .collect();
        Some(Self {
            version: p[0],
            blocks,
        })
    }
}

impl Describe for MonSpan {
    fn fields(&self) -> Vec<Field> {
        let mut fields = vec![
            Field::new("version", self.version),
            Field::new("numRfBlocks", self.blocks.len()),
        ];
        for block in &self.blocks {
            let peak = block.peak_bin();
            fields.push(Field::new(
                "block",
                format!(
                    "{}: center {:.3} MHz, span {:.1} MHz, res {:.1} kHz, PGA {} dB, \
                     peak {:.2} dB at {:.3} MHz",
                    block.band(),
                    f64::from(block.center_hz) / 1e6,
                    f64::from(block.span_hz) / 1e6,
                    f64::from(block.res_hz) / 1e3,
                    block.pga_db,
                    block.level_db(peak),
                    block.bin_hz(peak) / 1e6,
                ),
            ));
        }
        fields
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A MON-SPAN payload built from the HPG 1.51 interface description,
    /// 3.14.12, because the run1 recordings hold no MON-SPAN.
    type Level = fn(usize) -> u8;

    fn payload(blocks: &[(u32, u8, Level)]) -> Vec<u8> {
        let mut p = vec![0, blocks.len() as u8, 0, 0];
        for &(center_hz, pga_db, level) in blocks {
            p.extend((0..BINS).map(level));
            p.extend(128_000_000u32.to_le_bytes());
            p.extend(500_000u32.to_le_bytes());
            p.extend(center_hz.to_le_bytes());
            p.extend([pga_db, 0xAA, 0xAA, 0xAA]);
        }
        p
    }

    #[test]
    fn reads_each_rf_block() {
        let p = payload(&[
            (1_583_250_000, 54, |i| i as u8),
            (1_235_000_000, 47, |i| 255 - i as u8),
        ]);
        assert_eq!(p.len(), 4 + 2 * 272);
        let span = MonSpan::decode(&p).unwrap();
        assert_eq!(span.version, 0);
        let [l1, l2] = &span.blocks[..] else {
            panic!("two blocks expected");
        };
        assert_eq!(
            (l1.span_hz, l1.res_hz, l1.center_hz, l1.pga_db),
            (128_000_000, 500_000, 1_583_250_000, 54)
        );
        assert_eq!((l1.spectrum[0], l1.spectrum[255]), (0, 255));
        assert_eq!((l2.spectrum[0], l2.spectrum[255]), (255, 0));
        assert_eq!((l2.center_hz, l2.pga_db), (1_235_000_000, 47));
        assert_eq!((l1.band(), l2.band()), ("L1", "L2"));
        // 0.25 dB units.
        assert_eq!(l1.level_db(201), 50.25);
        assert_eq!((l1.peak_bin(), l2.peak_bin()), (255, 0));
    }

    #[test]
    fn puts_bin_127_on_the_center_frequency() {
        let span = MonSpan::decode(&payload(&[(1_583_250_000, 0, |_| 0)])).unwrap();
        let block = &span.blocks[0];
        assert_eq!(block.bin_hz(127), 1_583_250_000.0);
        // 128 MHz over 256 bins is 500 kHz for each bin.
        assert_eq!(block.bin_hz(128), 1_583_750_000.0);
        assert_eq!(block.bin_hz(0), 1_583_250_000.0 - 127.0 * 500_000.0);
    }

    #[test]
    fn rejects_a_short_block_and_reads_zero_blocks() {
        let p = payload(&[(1_583_250_000, 54, |_| 100)]);
        assert_eq!(MonSpan::decode(&p[..275]), None);
        assert_eq!(MonSpan::decode(&[]), None);
        assert_eq!(MonSpan::decode(&[0, 0, 0, 0]).unwrap().blocks, vec![]);
    }

    #[test]
    fn describes_the_peak_of_each_block() {
        let span = MonSpan::decode(&payload(&[(1_583_250_000, 54, |i| {
            if i == 111 { 200 } else { 120 }
        })]))
        .unwrap();
        let fields = span.fields();
        assert_eq!(fields[1], Field::new("numRfBlocks", 1));
        assert_eq!(
            fields[2].value,
            "L1: center 1583.250 MHz, span 128.0 MHz, res 500.0 kHz, PGA 54 dB, \
             peak 50.00 dB at 1575.250 MHz"
        );
    }
}
