//! UBX-NAV-SIG (0x01 0x43): one entry for each tracked signal, with its C/N0.

use super::bytes::{i16_at, u16_at, u32_at};
use super::{Describe, Field, Gnss};

/// One signal of a NAV-SIG message.
#[derive(Clone, Debug, PartialEq)]
pub struct SigInfo {
    pub gnss: Gnss,
    pub sv_id: u8,
    /// The u-blox signal ID. [`SigInfo::signal_name`] turns it into text.
    pub sig_id: u8,
    pub pr_residual_m: f32,
    pub cno_dbhz: u8,
    pub quality: SignalQuality,
    /// The receiver uses the pseudorange of this signal in its solution.
    pub used: bool,
}

impl SigInfo {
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
}

/// How far the receiver got with a signal, from the `qualityInd` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalQuality {
    NoSignal,
    Searching,
    Acquired,
    Unusable,
    CodeLocked,
    /// Code and carrier locked. The receiver reports 5, 6, and 7 for this.
    CarrierLocked,
}

impl SignalQuality {
    fn from_ind(ind: u8) -> Self {
        match ind {
            0 => Self::NoSignal,
            1 => Self::Searching,
            2 => Self::Acquired,
            3 => Self::Unusable,
            4 => Self::CodeLocked,
            _ => Self::CarrierLocked,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::NoSignal => "no signal",
            Self::Searching => "searching",
            Self::Acquired => "acquired",
            Self::Unusable => "unusable",
            Self::CodeLocked => "code lock",
            Self::CarrierLocked => "carrier lock",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavSig {
    pub itow_ms: u32,
    pub version: u8,
    pub signals: Vec<SigInfo>,
}

impl NavSig {
    pub fn decode(p: &[u8]) -> Option<Self> {
        const HEADER: usize = 8;
        const BLOCK: usize = 16;
        let count = usize::from(*p.get(5)?);
        if p.len() < HEADER + count * BLOCK {
            return None;
        }
        let signals = p[HEADER..HEADER + count * BLOCK]
            .as_chunks::<BLOCK>()
            .0
            .iter()
            .map(|b| SigInfo {
                gnss: Gnss::from_id(b[0]),
                sv_id: b[1],
                sig_id: b[2],
                pr_residual_m: f32::from(i16_at(b, 4)) * 0.1,
                cno_dbhz: b[6],
                quality: SignalQuality::from_ind(b[7]),
                used: u16_at(b, 10) & (1 << 3) != 0,
            })
            .collect();
        Some(Self {
            itow_ms: u32_at(p, 0),
            version: p[4],
            signals,
        })
    }
}

impl Describe for NavSig {
    fn fields(&self) -> Vec<Field> {
        let mut fields = vec![
            Field::new("iTOW", format!("{} ms", self.itow_ms)),
            Field::new("version", self.version),
            Field::new("numSigs", self.signals.len()),
        ];
        fields.extend(self.signals.iter().map(|sig| {
            let used = if sig.used { ", used" } else { "" };
            Field::new(
                "signal",
                format!(
                    "{} {}: {} dB-Hz, {}, prRes {:.1} m{used}",
                    sig.label(),
                    sig.signal_name(),
                    sig.cno_dbhz,
                    sig.quality.text(),
                    sig.pr_residual_m
                ),
            )
        }));
        fields
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_each_signal_block() {
        // iTOW 86598000, version 0, 3 signals: the first two blocks of a
        // NAV-SIG in run1 rx1, plus an unknown BeiDou signal ID.
        let mut p = vec![0x70, 0x61, 0x29, 0x05, 0, 3, 0, 0];
        p.extend_from_slice(&[0, 2, 0, 0, 0xCD, 0xFE, 41, 7, 0, 1, 0x29, 0, 0, 0, 0, 0]);
        p.extend_from_slice(&[0, 2, 4, 0, 0, 0, 0, 1, 0, 0, 0x01, 0, 0, 0, 0, 0]);
        p.extend_from_slice(&[3, 34, 9, 0, 0x0F, 0x00, 30, 4, 0, 0, 0x00, 0, 0, 0, 0, 0]);

        let sig = NavSig::decode(&p).unwrap();
        assert_eq!(sig.itow_ms, 86_598_000);
        assert_eq!(sig.signals.len(), 3);

        let l1 = &sig.signals[0];
        assert_eq!(
            (l1.label().as_str(), l1.signal_name().as_str()),
            ("G2", "L1C/A")
        );
        assert_eq!(
            (l1.cno_dbhz, l1.quality, l1.used),
            (41, SignalQuality::CarrierLocked, true)
        );
        assert!((l1.pr_residual_m - -30.7).abs() < 1e-4);

        let l2 = &sig.signals[1];
        assert_eq!(l2.signal_name(), "L2 CM");
        assert_eq!(
            (l2.cno_dbhz, l2.quality, l2.used),
            (0, SignalQuality::Searching, false)
        );

        let unknown = &sig.signals[2];
        assert_eq!(
            (unknown.label().as_str(), unknown.signal_name().as_str()),
            ("C34", "sig 9")
        );
        assert!((unknown.pr_residual_m - 1.5).abs() < 1e-4);

        // A payload shorter than numSigs blocks is malformed.
        assert_eq!(NavSig::decode(&p[..p.len() - 1]), None);
    }
}
