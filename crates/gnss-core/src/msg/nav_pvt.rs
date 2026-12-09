//! UBX-NAV-PVT (0x01 0x07): position, velocity, and time.

use super::bytes::{i32_at, u16_at, u32_at};
use super::{Describe, Field};

/// The GNSS fix type from NAV-PVT `fixType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FixType {
    #[default]
    NoFix,
    DeadReckoning,
    Fix2D,
    Fix3D,
    GnssDeadReckoning,
    TimeOnly,
}

impl FixType {
    fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Self::DeadReckoning,
            2 => Self::Fix2D,
            3 => Self::Fix3D,
            4 => Self::GnssDeadReckoning,
            5 => Self::TimeOnly,
            _ => Self::NoFix,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NoFix => "No fix",
            Self::DeadReckoning => "DR only",
            Self::Fix2D => "2D",
            Self::Fix3D => "3D",
            Self::GnssDeadReckoning => "GNSS + DR",
            Self::TimeOnly => "Time only",
        }
    }
}

/// The RTK state from NAV-PVT `flags.carrSoln`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarrierSolution {
    #[default]
    None,
    Float,
    Fixed,
}

impl CarrierSolution {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "No RTK",
            Self::Float => "RTK float",
            Self::Fixed => "RTK fixed",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavPvt {
    pub itow_ms: u32,
    /// UTC date and time as year, month, day, hour, minute, second.
    pub utc: (u16, u8, u8, u8, u8, u8),
    pub fix_type: FixType,
    pub gnss_fix_ok: bool,
    pub carrier: CarrierSolution,
    pub num_sv: u8,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub height_msl_m: f64,
    pub h_acc_m: f64,
    pub v_acc_m: f64,
    pub ground_speed_mps: f64,
}

impl NavPvt {
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < 92 {
            return None;
        }
        let flags = p[21];
        Some(Self {
            itow_ms: u32_at(p, 0),
            utc: (u16_at(p, 4), p[6], p[7], p[8], p[9], p[10]),
            fix_type: FixType::from_byte(p[20]),
            gnss_fix_ok: flags & 0x01 != 0,
            carrier: match (flags >> 6) & 0x03 {
                1 => CarrierSolution::Float,
                2 => CarrierSolution::Fixed,
                _ => CarrierSolution::None,
            },
            num_sv: p[23],
            lon_deg: f64::from(i32_at(p, 24)) * 1e-7,
            lat_deg: f64::from(i32_at(p, 28)) * 1e-7,
            height_msl_m: f64::from(i32_at(p, 36)) * 1e-3,
            h_acc_m: f64::from(u32_at(p, 40)) * 1e-3,
            v_acc_m: f64::from(u32_at(p, 44)) * 1e-3,
            ground_speed_mps: f64::from(i32_at(p, 60)) * 1e-3,
        })
    }

    /// UTC as "2026-12-07 00:05:06".
    pub fn utc_text(&self) -> String {
        let (year, month, day, hour, minute, second) = self.utc;
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
    }
}

impl Describe for NavPvt {
    fn fields(&self) -> Vec<Field> {
        vec![
            Field::new("iTOW", format!("{} ms", self.itow_ms)),
            Field::new("UTC", self.utc_text()),
            Field::new("fixType", self.fix_type.label()),
            Field::new("gnssFixOK", self.gnss_fix_ok),
            Field::new("carrSoln", self.carrier.label()),
            Field::new("numSV", self.num_sv),
            Field::new("lat", format!("{:.7} deg", self.lat_deg)),
            Field::new("lon", format!("{:.7} deg", self.lon_deg)),
            Field::new("hMSL", format!("{:.3} m", self.height_msl_m)),
            Field::new("hAcc", format!("{:.3} m", self.h_acc_m)),
            Field::new("vAcc", format!("{:.3} m", self.v_acc_m)),
            Field::new("gSpeed", format!("{:.3} m/s", self.ground_speed_mps)),
        ]
    }
}
