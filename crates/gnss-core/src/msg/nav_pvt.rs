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

/// The age of the newest RTK correction, from NAV-PVT
/// `flags3.lastCorrectionAge`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CorrectionAge(u8);

impl CorrectionAge {
    /// Such as "2 to 5 s", or None when the receiver has no correction.
    pub fn label(self) -> Option<&'static str> {
        Some(match self.0 {
            0 => return None,
            1 => "below 1 s",
            2 => "1 to 2 s",
            3 => "2 to 5 s",
            4 => "5 to 10 s",
            5 => "10 to 15 s",
            6 => "15 to 20 s",
            7 => "20 to 30 s",
            8 => "30 to 45 s",
            9 => "45 to 60 s",
            10 => "60 to 90 s",
            11 => "90 to 120 s",
            _ => "120 s or more",
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavPvt {
    pub itow_ms: u32,
    /// UTC date and time as year, month, day, hour, minute, second.
    pub utc: (u16, u8, u8, u8, u8, u8),
    /// The fraction of the second to add to `utc`, from -1e9 to 1e9 ns.
    pub nano_ns: i32,
    pub valid_date: bool,
    pub valid_time: bool,
    /// The UTC time of day has no unknown whole seconds.
    pub fully_resolved: bool,
    /// The receiver can tell if the date and time are confirmed.
    pub confirmed_available: bool,
    pub confirmed_date: bool,
    pub confirmed_time: bool,
    pub t_acc_ns: u32,
    pub fix_type: FixType,
    pub gnss_fix_ok: bool,
    /// The receiver applied differential corrections.
    pub diff_soln: bool,
    pub carrier: CarrierSolution,
    pub num_sv: u8,
    pub lat_deg: f64,
    pub lon_deg: f64,
    /// Height above the ellipsoid.
    pub height_m: f64,
    /// Height above mean sea level.
    pub height_msl_m: f64,
    pub h_acc_m: f64,
    pub v_acc_m: f64,
    pub vel_n_mps: f64,
    pub vel_e_mps: f64,
    pub vel_d_mps: f64,
    pub ground_speed_mps: f64,
    /// The heading of motion in 2D.
    pub head_motion_deg: f64,
    pub speed_acc_mps: f64,
    pub heading_acc_deg: f64,
    pub pdop: f64,
    /// The receiver marks the position as not valid.
    pub invalid_llh: bool,
    pub correction_age: CorrectionAge,
    /// The heading of the vehicle (ZED-F9K), when `head_vehicle_valid`.
    pub head_vehicle_deg: f64,
    pub head_vehicle_valid: bool,
}

impl NavPvt {
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < 92 {
            return None;
        }
        let valid = p[11];
        let flags = p[21];
        let flags2 = p[22];
        let flags3 = u16_at(p, 78);
        let mm = |at| f64::from(i32_at(p, at)) * 1e-3;
        let mm_unsigned = |at| f64::from(u32_at(p, at)) * 1e-3;
        let deg_1e5 = |at| f64::from(i32_at(p, at)) * 1e-5;
        Some(Self {
            itow_ms: u32_at(p, 0),
            utc: (u16_at(p, 4), p[6], p[7], p[8], p[9], p[10]),
            nano_ns: i32_at(p, 16),
            valid_date: valid & 0x01 != 0,
            valid_time: valid & 0x02 != 0,
            fully_resolved: valid & 0x04 != 0,
            confirmed_available: flags2 & 0x20 != 0,
            confirmed_date: flags2 & 0x40 != 0,
            confirmed_time: flags2 & 0x80 != 0,
            t_acc_ns: u32_at(p, 12),
            fix_type: FixType::from_byte(p[20]),
            gnss_fix_ok: flags & 0x01 != 0,
            diff_soln: flags & 0x02 != 0,
            carrier: match (flags >> 6) & 0x03 {
                1 => CarrierSolution::Float,
                2 => CarrierSolution::Fixed,
                _ => CarrierSolution::None,
            },
            num_sv: p[23],
            lon_deg: f64::from(i32_at(p, 24)) * 1e-7,
            lat_deg: f64::from(i32_at(p, 28)) * 1e-7,
            height_m: mm(32),
            height_msl_m: mm(36),
            h_acc_m: mm_unsigned(40),
            v_acc_m: mm_unsigned(44),
            vel_n_mps: mm(48),
            vel_e_mps: mm(52),
            vel_d_mps: mm(56),
            ground_speed_mps: mm(60),
            head_motion_deg: deg_1e5(64),
            speed_acc_mps: mm_unsigned(68),
            heading_acc_deg: f64::from(u32_at(p, 72)) * 1e-5,
            pdop: f64::from(u16_at(p, 76)) * 0.01,
            invalid_llh: flags3 & 0x01 != 0,
            correction_age: CorrectionAge(((flags3 >> 1) & 0x0F) as u8),
            head_vehicle_deg: deg_1e5(84),
            head_vehicle_valid: flags & 0x20 != 0,
        })
    }

    /// UTC as "2026-12-07 00:05:06".
    pub fn utc_text(&self) -> String {
        let (year, month, day, hour, minute, second) = self.utc;
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
    }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

impl Describe for NavPvt {
    fn fields(&self) -> Vec<Field> {
        vec![
            Field::new("iTOW", format!("{} ms", self.itow_ms)),
            Field::new("UTC", self.utc_text()),
            Field::new(
                "valid",
                format!(
                    "date {}, time {}, fully resolved {}",
                    yes_no(self.valid_date),
                    yes_no(self.valid_time),
                    yes_no(self.fully_resolved)
                ),
            ),
            Field::new("tAcc", format!("{} ns", self.t_acc_ns)),
            Field::new("nano", format!("{} ns", self.nano_ns)),
            Field::new("fixType", self.fix_type.label()),
            Field::new("gnssFixOK", self.gnss_fix_ok),
            Field::new("diffSoln", self.diff_soln),
            Field::new("carrSoln", self.carrier.label()),
            Field::new(
                "confirmed",
                if self.confirmed_available {
                    format!(
                        "date {}, time {}",
                        yes_no(self.confirmed_date),
                        yes_no(self.confirmed_time)
                    )
                } else {
                    "not available".to_owned()
                },
            ),
            Field::new("numSV", self.num_sv),
            Field::new("lon", format!("{:.7} deg", self.lon_deg)),
            Field::new("lat", format!("{:.7} deg", self.lat_deg)),
            Field::new("height", format!("{:.3} m", self.height_m)),
            Field::new("hMSL", format!("{:.3} m", self.height_msl_m)),
            Field::new("hAcc", format!("{:.3} m", self.h_acc_m)),
            Field::new("vAcc", format!("{:.3} m", self.v_acc_m)),
            Field::new("velN", format!("{:.3} m/s", self.vel_n_mps)),
            Field::new("velE", format!("{:.3} m/s", self.vel_e_mps)),
            Field::new("velD", format!("{:.3} m/s", self.vel_d_mps)),
            Field::new("gSpeed", format!("{:.3} m/s", self.ground_speed_mps)),
            Field::new("headMot", format!("{:.5} deg", self.head_motion_deg)),
            Field::new("sAcc", format!("{:.3} m/s", self.speed_acc_mps)),
            Field::new("headAcc", format!("{:.5} deg", self.heading_acc_deg)),
            Field::new("pDOP", format!("{:.2}", self.pdop)),
            Field::new("invalidLlh", self.invalid_llh),
            Field::new(
                "lastCorrectionAge",
                self.correction_age.label().unwrap_or("none"),
            ),
            Field::new(
                "headVeh",
                if self.head_vehicle_valid {
                    format!("{:.5} deg", self.head_vehicle_deg)
                } else {
                    "not valid".to_owned()
                },
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // NAV-PVT number 200 of rx2 in testdata/run1. The expected values come
    // from a separate Python `struct` decoder, not from this crate.
    const RX2_PVT_200: &str = "50132905ea070c07000228371f000000e599ffff0301ea059de3163f\
        6008850cc907000037630000e11800007e0f00000e00000004000000ebffffff0e00000058510801\
        e100000080a812012d0100002c2e4c330000000000000000";

    fn payload(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn decodes_a_3d_fix_from_run1() {
        let pvt = NavPvt::decode(&payload(RX2_PVT_200)).unwrap();
        assert_eq!(pvt.itow_ms, 86_578_000);
        assert_eq!(pvt.utc, (2026, 12, 7, 0, 2, 40));
        assert_eq!(pvt.nano_ns, -26_139);
        assert_eq!(pvt.t_acc_ns, 31);
        assert!(pvt.valid_date && pvt.valid_time && pvt.fully_resolved);
        assert!(pvt.confirmed_available && pvt.confirmed_date && pvt.confirmed_time);
        assert_eq!(pvt.fix_type, FixType::Fix3D);
        assert!(pvt.gnss_fix_ok && !pvt.diff_soln && !pvt.head_vehicle_valid);
        assert_eq!(pvt.carrier, CarrierSolution::None);
        assert_eq!(pvt.num_sv, 5);
        assert!(close(pvt.lon_deg, 105.846_466_9));
        assert!(close(pvt.lat_deg, 21.004_502_4));
        assert!(close(pvt.height_m, 1.993));
        assert!(close(pvt.height_msl_m, 25.399));
        assert!(close(pvt.h_acc_m, 6.369));
        assert!(close(pvt.v_acc_m, 3.966));
        assert!(close(pvt.vel_n_mps, 0.014));
        assert!(close(pvt.vel_e_mps, 0.004));
        assert!(close(pvt.vel_d_mps, -0.021));
        assert!(close(pvt.ground_speed_mps, 0.014));
        assert!(close(pvt.head_motion_deg, 173.223_28));
        assert!(close(pvt.speed_acc_mps, 0.225));
        assert!(close(pvt.heading_acc_deg, 180.0));
        assert!(close(pvt.pdop, 3.01));
        assert!(!pvt.invalid_llh);
        assert_eq!(pvt.correction_age.label(), None);
        assert_eq!(NavPvt::decode(&payload(RX2_PVT_200)[..91]), None);
    }

    #[test]
    fn reads_rtk_fixed_and_the_correction_age() {
        let mut p = payload(RX2_PVT_200);
        // carrSoln = 2 (fixed), headVehValid, diffSoln, gnssFixOK.
        p[21] = 0b1010_0011;
        // invalidLlh and lastCorrectionAge = 3 (2 to 5 s).
        p[78] = 0b0000_0111;
        p[84..88].copy_from_slice(&(-9_000_000_i32).to_le_bytes());
        let pvt = NavPvt::decode(&p).unwrap();
        assert_eq!(pvt.carrier, CarrierSolution::Fixed);
        assert!(pvt.diff_soln && pvt.gnss_fix_ok && pvt.head_vehicle_valid);
        assert!(pvt.invalid_llh);
        assert_eq!(pvt.correction_age.label(), Some("2 to 5 s"));
        assert!(close(pvt.head_vehicle_deg, -90.0));

        p[21] = 0b0100_0001;
        p[78] = 12 << 1;
        let pvt = NavPvt::decode(&p).unwrap();
        assert_eq!(pvt.carrier, CarrierSolution::Float);
        assert!(!pvt.invalid_llh);
        assert_eq!(pvt.correction_age.label(), Some("120 s or more"));
    }
}
