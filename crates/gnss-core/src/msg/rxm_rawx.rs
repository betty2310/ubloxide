//! UBX-RXM-RAWX (0x02 0x15): the raw measurements of each tracked signal at
//! one receiver epoch. Pseudorange, carrier phase, and Doppler are what a
//! post-processing or spoofing analysis starts from.

use super::bytes::u16_at;
use super::{Describe, Field, Gnss};

/// One signal of an RXM-RAWX message.
#[derive(Clone, Debug, PartialEq)]
pub struct RawMeas {
    /// Pseudorange, m. Valid only when [`TrackStatus::pr_valid`] is set.
    pub pr_m: f64,
    /// Carrier phase, cycles. Valid only when [`TrackStatus::cp_valid`] is
    /// set.
    pub cp_cycles: f64,
    /// Doppler, Hz. Positive when the satellite comes closer.
    pub doppler_hz: f32,
    pub gnss: Gnss,
    pub sv_id: u8,
    /// The u-blox signal ID. [`RawMeas::signal_name`] turns it into text.
    pub sig_id: u8,
    /// The `freqId` field: the GLONASS frequency slot + 7. Other
    /// constellations do not use it. See [`RawMeas::freq_slot`].
    pub freq_id: u8,
    /// Time since the receiver locked to the carrier, ms. The receiver stops
    /// it at 64500 ms. A drop to a low value marks a cycle slip or a new
    /// lock.
    pub locktime_ms: u16,
    pub cno_dbhz: u8,
    /// The 4-bit `prStd` code. [`RawMeas::pr_stdev_m`] scales it.
    pub pr_std: u8,
    /// The 4-bit `cpStd` code. [`RawMeas::cp_stdev_cycles`] scales it.
    pub cp_std: u8,
    /// The 4-bit `doStd` code. [`RawMeas::doppler_stdev_hz`] scales it.
    pub do_std: u8,
    pub track: TrackStatus,
}

/// The `trkStat` flags of one measurement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrackStatus {
    /// The pseudorange is valid.
    pub pr_valid: bool,
    /// The carrier phase is valid.
    pub cp_valid: bool,
    /// The half cycle ambiguity of the carrier phase is resolved.
    pub half_cyc: bool,
    /// The receiver subtracted a half cycle from the carrier phase.
    pub sub_half_cyc: bool,
}

impl TrackStatus {
    fn from_bits(bits: u8) -> Self {
        Self {
            pr_valid: bits & 0x01 != 0,
            cp_valid: bits & 0x02 != 0,
            half_cyc: bits & 0x04 != 0,
            sub_half_cyc: bits & 0x08 != 0,
        }
    }

    /// The set flags, such as "PR CP ½", or "none".
    pub fn text(self) -> String {
        let flags: Vec<&str> = [
            (self.pr_valid, "PR"),
            (self.cp_valid, "CP"),
            (self.half_cyc, "½"),
            (self.sub_half_cyc, "-½"),
        ]
        .into_iter()
        .filter_map(|(set, name)| set.then_some(name))
        .collect();
        if flags.is_empty() {
            "none".to_owned()
        } else {
            flags.join(" ")
        }
    }
}

impl RawMeas {
    /// The satellite, such as "G12", as in [`super::SatInfo::label`].
    pub fn label(&self) -> String {
        format!("{}{}", self.gnss.prefix(), self.sv_id)
    }

    /// The signal, such as "L1C/A", or "sig 9" for an ID with no name.
    pub fn signal_name(&self) -> String {
        match self.gnss.signal_name(self.sig_id) {
            Some(name) => name.to_owned(),
            None => format!("sig {}", self.sig_id),
        }
    }

    /// The GLONASS frequency slot, -7 to +6. None for other constellations.
    pub fn freq_slot(&self) -> Option<i8> {
        (self.gnss == Gnss::Glonass).then(|| self.freq_id as i8 - 7)
    }

    /// Pseudorange standard deviation: 0.01 × 2^n m.
    pub fn pr_stdev_m(&self) -> f64 {
        0.01 * f64::from(1u32 << self.pr_std)
    }

    /// Carrier phase standard deviation: 0.004 × n cycles. None for the code
    /// 15, which the receiver sends when it has no value.
    pub fn cp_stdev_cycles(&self) -> Option<f64> {
        (self.cp_std != 0x0F).then(|| 0.004 * f64::from(self.cp_std))
    }

    /// Doppler standard deviation: 0.002 × 2^n Hz.
    pub fn doppler_stdev_hz(&self) -> f64 {
        0.002 * f64::from(1u32 << self.do_std)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RxmRawx {
    /// Receiver time of week, s, in the receiver's local time base.
    pub rcv_tow_s: f64,
    /// GPS week of the receiver's local time base.
    pub week: u16,
    /// GPS leap seconds (GPS - UTC).
    pub leap_s: i8,
    /// `recStat` bit 0: the receiver determined the leap seconds.
    pub leap_sec_known: bool,
    /// `recStat` bit 1: the receiver applied a clock reset. Pseudorange and
    /// carrier phase jump at this epoch.
    pub clk_reset: bool,
    pub version: u8,
    /// In the order of the message.
    pub measurements: Vec<RawMeas>,
}

impl RxmRawx {
    pub fn decode(p: &[u8]) -> Option<Self> {
        const HEADER: usize = 16;
        const BLOCK: usize = 32;
        let count = usize::from(*p.get(11)?);
        if p.len() < HEADER + count * BLOCK {
            return None;
        }
        let measurements = p[HEADER..HEADER + count * BLOCK]
            .as_chunks::<BLOCK>()
            .0
            .iter()
            .map(|b| RawMeas {
                pr_m: f64_at(b, 0),
                cp_cycles: f64_at(b, 8),
                doppler_hz: f32::from_le_bytes([b[16], b[17], b[18], b[19]]),
                gnss: Gnss::from_id(b[20]),
                sv_id: b[21],
                sig_id: b[22],
                freq_id: b[23],
                locktime_ms: u16_at(b, 24),
                cno_dbhz: b[26],
                pr_std: b[27] & 0x0F,
                cp_std: b[28] & 0x0F,
                do_std: b[29] & 0x0F,
                track: TrackStatus::from_bits(b[30]),
            })
            .collect();
        Some(Self {
            rcv_tow_s: f64_at(p, 0),
            week: u16_at(p, 8),
            leap_s: p[10] as i8,
            leap_sec_known: p[12] & 0x01 != 0,
            clk_reset: p[12] & 0x02 != 0,
            version: p[13],
            measurements,
        })
    }
}

fn f64_at(p: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(p[at..at + 8].try_into().expect("8 bytes"))
}

impl Describe for RxmRawx {
    fn fields(&self) -> Vec<Field> {
        let mut fields = vec![
            Field::new("rcvTow", format!("{:.3} s", self.rcv_tow_s)),
            Field::new("week", self.week),
            Field::new("leapS", format!("{} s", self.leap_s)),
            Field::new("numMeas", self.measurements.len()),
            Field::new(
                "recStat",
                format!(
                    "leap seconds {}, clock reset {}",
                    if self.leap_sec_known {
                        "determined"
                    } else {
                        "not determined"
                    },
                    if self.clk_reset { "yes" } else { "no" }
                ),
            ),
            Field::new("version", self.version),
        ];
        fields.extend(self.measurements.iter().map(|m| {
            let slot = match m.freq_slot() {
                Some(slot) => format!(" k={slot:+}"),
                None => String::new(),
            };
            let cp_std = match m.cp_stdev_cycles() {
                Some(std) => format!("±{std:.3}"),
                None => "±?".to_owned(),
            };
            Field::new(
                "meas",
                format!(
                    "{} {}{slot}: {} dB-Hz, pr {:.3} m ±{:.2}, cp {:.3} cyc {cp_std}, \
                     do {:.3} Hz ±{:.3}, lock {} ms, trk {}",
                    m.label(),
                    m.signal_name(),
                    m.cno_dbhz,
                    m.pr_m,
                    m.pr_stdev_m(),
                    m.cp_cycles,
                    m.doppler_hz,
                    m.doppler_stdev_hz(),
                    m.locktime_ms,
                    m.track.text()
                ),
            )
        }));
        fields
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One measurement block, laid out as in the F9 interface description.
    #[allow(clippy::too_many_arguments)]
    fn block(
        pr: f64,
        cp: f64,
        doppler: f32,
        ids: [u8; 4],
        locktime: u16,
        cno: u8,
        stds: [u8; 3],
        trk: u8,
    ) -> Vec<u8> {
        let mut b = Vec::with_capacity(32);
        b.extend_from_slice(&pr.to_le_bytes());
        b.extend_from_slice(&cp.to_le_bytes());
        b.extend_from_slice(&doppler.to_le_bytes());
        b.extend_from_slice(&ids);
        b.extend_from_slice(&locktime.to_le_bytes());
        b.push(cno);
        b.extend_from_slice(&stds);
        b.push(trk);
        b.push(0);
        b
    }

    /// A GPS, a GLONASS, and a Galileo measurement, with values chosen so
    /// that each field and flag differs from its neighbors. pyubx2 1.4.2
    /// decodes this payload to the same values.
    fn sample_payload() -> Vec<u8> {
        // rcvTow 345600.5 s, week 2448, leapS 18, 3 measurements, recStat
        // leapSec and clkReset, version 1.
        let mut p = Vec::new();
        p.extend_from_slice(&345_600.5f64.to_le_bytes());
        p.extend_from_slice(&2448u16.to_le_bytes());
        p.extend_from_slice(&[18, 3, 0x03, 0x01, 0, 0]);
        // G5 L1C/A, all flags set.
        p.extend(block(
            21_534_038.278_984_997,
            113_162_106.420_050_32,
            -1130.3528,
            [0, 5, 0, 0],
            64_500,
            41,
            [6, 11, 9],
            0x0F,
        ));
        // R3 L2 OF in slot -5 (freqId 2), carrier phase not valid.
        p.extend(block(
            19_876_543.25,
            0.0,
            2500.5,
            [6, 3, 2, 2],
            0,
            33,
            [0x75, 0x0F, 0xF4],
            0x01,
        ));
        // E11 E5b I in no slot, nothing valid.
        p.extend(block(
            -1.0,
            -2.0,
            0.0,
            [2, 11, 5, 0],
            1234,
            0,
            [15, 0, 0],
            0x00,
        ));
        p
    }

    #[test]
    fn decodes_the_header_and_each_measurement() {
        let p = sample_payload();
        let raw = RxmRawx::decode(&p).unwrap();
        assert_eq!(raw.rcv_tow_s, 345_600.5);
        assert_eq!((raw.week, raw.leap_s, raw.version), (2448, 18, 1));
        assert!(raw.leap_sec_known && raw.clk_reset);
        assert_eq!(raw.measurements.len(), 3);

        let g5 = &raw.measurements[0];
        assert_eq!(
            (g5.label().as_str(), g5.signal_name().as_str()),
            ("G5", "L1C/A")
        );
        assert_eq!(g5.pr_m, 21_534_038.278_984_997);
        assert_eq!(g5.cp_cycles, 113_162_106.420_050_32);
        assert_eq!(g5.doppler_hz, -1130.3528);
        assert_eq!((g5.locktime_ms, g5.cno_dbhz), (64_500, 41));
        assert_eq!(g5.freq_slot(), None);
        assert!((g5.pr_stdev_m() - 0.64).abs() < 1e-12);
        assert!((g5.cp_stdev_cycles().unwrap() - 0.044).abs() < 1e-12);
        assert!((g5.doppler_stdev_hz() - 1.024).abs() < 1e-12);
        assert_eq!(g5.track.text(), "PR CP ½ -½");

        // The upper 4 bits of each stdev byte are reserved and ignored.
        let r3 = &raw.measurements[1];
        assert_eq!(
            (r3.label().as_str(), r3.signal_name().as_str()),
            ("R3", "L2 OF")
        );
        assert_eq!(r3.freq_slot(), Some(-5));
        assert_eq!((r3.pr_std, r3.cp_std, r3.do_std), (5, 15, 4));
        assert_eq!(r3.cp_stdev_cycles(), None);
        assert_eq!(
            r3.track,
            TrackStatus {
                pr_valid: true,
                ..TrackStatus::default()
            }
        );

        let e11 = &raw.measurements[2];
        assert_eq!(
            (e11.label().as_str(), e11.signal_name().as_str()),
            ("E11", "E5b I")
        );
        assert!((e11.pr_stdev_m() - 327.68).abs() < 1e-9);
        assert_eq!(e11.track.text(), "none");

        // A payload shorter than numMeas blocks is malformed.
        assert_eq!(RxmRawx::decode(&p[..p.len() - 1]), None);
        assert_eq!(RxmRawx::decode(&p[..11]), None);
    }

    #[test]
    fn lists_the_fields_for_the_monitor() {
        let fields = RxmRawx::decode(&sample_payload()).unwrap().fields();
        let names: Vec<_> = fields.iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            [
                "rcvTow", "week", "leapS", "numMeas", "recStat", "version", "meas", "meas", "meas"
            ]
        );
        assert_eq!(fields[0].value, "345600.500 s");
        assert_eq!(fields[4].value, "leap seconds determined, clock reset yes");
        assert_eq!(
            fields[6].value,
            "G5 L1C/A: 41 dB-Hz, pr 21534038.279 m ±0.64, cp 113162106.420 cyc ±0.044, \
             do -1130.353 Hz ±1.024, lock 64500 ms, trk PR CP ½ -½"
        );
        assert_eq!(
            fields[7].value,
            "R3 L2 OF k=-5: 33 dB-Hz, pr 19876543.250 m ±0.32, cp 0.000 cyc ±?, \
             do 2500.500 Hz ±0.032, lock 0 ms, trk PR"
        );
    }
}
