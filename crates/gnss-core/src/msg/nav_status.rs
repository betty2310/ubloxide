//! UBX-NAV-STATUS (0x01 0x03): the fix status and the spoofing detection state.

use super::bytes::u32_at;
use super::{Describe, Field, FixType};

/// NAV-STATUS `flags2.spoofDetState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpoofDetState {
    /// Unknown, or the detector is off.
    #[default]
    Unknown,
    NotSpoofed,
    Indicated,
    MultipleIndications,
}

impl SpoofDetState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown or off",
            Self::NotSpoofed => "No spoofing",
            Self::Indicated => "Spoofing indicated",
            Self::MultipleIndications => "Multiple spoofing indications",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavStatus {
    pub itow_ms: u32,
    pub gps_fix: FixType,
    pub gps_fix_ok: bool,
    pub spoof_det: SpoofDetState,
    /// Time to first fix.
    pub ttff_ms: u32,
    /// Time since the receiver started or reset.
    pub msss_ms: u32,
}

impl NavStatus {
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < 16 {
            return None;
        }
        Some(Self {
            itow_ms: u32_at(p, 0),
            gps_fix: match p[4] {
                1 => FixType::DeadReckoning,
                2 => FixType::Fix2D,
                3 => FixType::Fix3D,
                4 => FixType::GnssDeadReckoning,
                5 => FixType::TimeOnly,
                _ => FixType::NoFix,
            },
            gps_fix_ok: p[5] & 0x01 != 0,
            spoof_det: match (p[7] >> 3) & 0x03 {
                1 => SpoofDetState::NotSpoofed,
                2 => SpoofDetState::Indicated,
                3 => SpoofDetState::MultipleIndications,
                _ => SpoofDetState::Unknown,
            },
            ttff_ms: u32_at(p, 8),
            msss_ms: u32_at(p, 12),
        })
    }
}

impl Describe for NavStatus {
    fn fields(&self) -> Vec<Field> {
        vec![
            Field::new("iTOW", format!("{} ms", self.itow_ms)),
            Field::new("gpsFix", self.gps_fix.label()),
            Field::new("gpsFixOk", self.gps_fix_ok),
            Field::new("spoofDetState", self.spoof_det.label()),
            Field::new("ttff", format!("{} ms", self.ttff_ms)),
            Field::new("msss", format!("{} ms", self.msss_ms)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // HPG 1.51 interface description, 3.15.20.
    #[test]
    fn reads_the_spoofing_state_from_flags2_bits_4_and_3() {
        // gpsFix 3, gpsFixOk, flags2 = spoofDetState 2 with psmState 1 and
        // carrSoln 2 around it, so a wrong shift reads another value.
        let mut p = vec![0x10, 0x27, 0, 0, 3, 0b1101, 0, 0b1001_0001];
        p.extend(5_000u32.to_le_bytes());
        p.extend(65_000u32.to_le_bytes());
        assert_eq!(
            NavStatus::decode(&p),
            Some(NavStatus {
                itow_ms: 10_000,
                gps_fix: FixType::Fix3D,
                gps_fix_ok: true,
                spoof_det: SpoofDetState::Indicated,
                ttff_ms: 5_000,
                msss_ms: 65_000,
            })
        );
        p[7] = 0b0001_1000;
        assert_eq!(
            NavStatus::decode(&p).unwrap().spoof_det,
            SpoofDetState::MultipleIndications
        );
        assert_eq!(NavStatus::decode(&p[..15]), None);
    }
}
