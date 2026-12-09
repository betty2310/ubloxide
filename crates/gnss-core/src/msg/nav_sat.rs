//! UBX-NAV-SAT (0x01 0x35): one entry for each satellite the receiver knows.

use super::bytes::u32_at;
use super::{Describe, Field, Gnss};

/// One satellite of a NAV-SAT message.
#[derive(Clone, Debug, PartialEq)]
pub struct SatInfo {
    pub gnss: Gnss,
    pub sv_id: u8,
    pub cno_dbhz: u8,
    /// None when the receiver does not know the elevation yet.
    pub elevation_deg: Option<i8>,
    pub azimuth_deg: i16,
    /// The receiver uses this satellite in its navigation solution.
    pub used: bool,
}

impl SatInfo {
    /// A short name such as "G12".
    pub fn label(&self) -> String {
        format!("{}{}", self.gnss.prefix(), self.sv_id)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavSat {
    pub itow_ms: u32,
    pub satellites: Vec<SatInfo>,
}

impl NavSat {
    pub fn decode(p: &[u8]) -> Option<Self> {
        const HEADER: usize = 8;
        const BLOCK: usize = 12;
        let count = usize::from(*p.get(5)?);
        if p.len() < HEADER + count * BLOCK {
            return None;
        }
        let satellites = p[HEADER..HEADER + count * BLOCK]
            .as_chunks::<BLOCK>()
            .0
            .iter()
            .map(|b| {
                let elevation = b[3] as i8;
                SatInfo {
                    gnss: Gnss::from_id(b[0]),
                    sv_id: b[1],
                    cno_dbhz: b[2],
                    elevation_deg: (-90..=90).contains(&elevation).then_some(elevation),
                    azimuth_deg: i16::from_le_bytes([b[4], b[5]]),
                    used: u32_at(b, 8) & (1 << 3) != 0,
                }
            })
            .collect();
        Some(Self {
            itow_ms: u32_at(p, 0),
            satellites,
        })
    }
}

impl Describe for NavSat {
    fn fields(&self) -> Vec<Field> {
        let mut fields = vec![
            Field::new("iTOW", format!("{} ms", self.itow_ms)),
            Field::new("numSvs", self.satellites.len()),
        ];
        fields.extend(self.satellites.iter().map(|sat| {
            let elevation = sat
                .elevation_deg
                .map_or("?".to_owned(), |el| el.to_string());
            let used = if sat.used { ", used" } else { "" };
            Field::new(
                "satellite",
                format!(
                    "{}: {} dB-Hz, el {elevation}°, az {}°{used}",
                    sat.label(),
                    sat.cno_dbhz,
                    sat.azimuth_deg
                ),
            )
        }));
        fields
    }
}
