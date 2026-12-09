//! UBX-NAV-HPPOSLLH (0x01 0x14): the high-precision position.
//!
//! Each value is a standard part and a high-precision part. The sum has a
//! resolution of 1e-9 deg and 0.1 mm, which RTK needs.

use super::bytes::{i32_at, u32_at};
use super::{Describe, Field};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavHpPosLlh {
    pub version: u8,
    pub itow_ms: u32,
    /// The receiver marks the position as not valid.
    pub invalid_llh: bool,
    pub lat_deg: f64,
    pub lon_deg: f64,
    /// Height above the ellipsoid.
    pub height_m: f64,
    /// Height above mean sea level.
    pub height_msl_m: f64,
    pub h_acc_m: f64,
    pub v_acc_m: f64,
}

impl NavHpPosLlh {
    pub fn decode(p: &[u8]) -> Option<Self> {
        if p.len() < 36 {
            return None;
        }
        let high = |at: usize| f64::from(p[at] as i8);
        Some(Self {
            version: p[0],
            invalid_llh: p[3] & 0x01 != 0,
            itow_ms: u32_at(p, 4),
            lon_deg: f64::from(i32_at(p, 8)) * 1e-7 + high(24) * 1e-9,
            lat_deg: f64::from(i32_at(p, 12)) * 1e-7 + high(25) * 1e-9,
            height_m: f64::from(i32_at(p, 16)) * 1e-3 + high(26) * 1e-4,
            height_msl_m: f64::from(i32_at(p, 20)) * 1e-3 + high(27) * 1e-4,
            h_acc_m: f64::from(u32_at(p, 28)) * 1e-4,
            v_acc_m: f64::from(u32_at(p, 32)) * 1e-4,
        })
    }
}

impl Describe for NavHpPosLlh {
    fn fields(&self) -> Vec<Field> {
        vec![
            Field::new("version", self.version),
            Field::new("invalidLlh", self.invalid_llh),
            Field::new("iTOW", format!("{} ms", self.itow_ms)),
            Field::new("lon", format!("{:.9} deg", self.lon_deg)),
            Field::new("lat", format!("{:.9} deg", self.lat_deg)),
            Field::new("height", format!("{:.4} m", self.height_m)),
            Field::new("hMSL", format!("{:.4} m", self.height_msl_m)),
            Field::new("hAcc", format!("{:.4} m", self.h_acc_m)),
            Field::new("vAcc", format!("{:.4} m", self.v_acc_m)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn adds_the_high_precision_parts() {
        let mut p = vec![0_u8; 36];
        p[3] = 0x00;
        p[4..8].copy_from_slice(&86_578_000_u32.to_le_bytes());
        p[8..12].copy_from_slice(&1_058_464_669_i32.to_le_bytes());
        p[12..16].copy_from_slice(&210_045_024_i32.to_le_bytes());
        p[16..20].copy_from_slice(&(-1_993_i32).to_le_bytes());
        p[20..24].copy_from_slice(&25_399_i32.to_le_bytes());
        // The high-precision parts are signed and can lower a value.
        p[24] = (-37_i8) as u8;
        p[25] = 99;
        p[26] = (-9_i8) as u8;
        p[27] = 4;
        p[28..32].copy_from_slice(&142_u32.to_le_bytes());
        p[32..36].copy_from_slice(&205_u32.to_le_bytes());

        let hp = NavHpPosLlh::decode(&p).unwrap();
        assert_eq!(hp.itow_ms, 86_578_000);
        assert!(!hp.invalid_llh);
        assert!(close(hp.lon_deg, 105.846_466_863));
        assert!(close(hp.lat_deg, 21.004_502_499));
        assert!(close(hp.height_m, -1.9939));
        assert!(close(hp.height_msl_m, 25.3994));
        assert!(close(hp.h_acc_m, 0.0142));
        assert!(close(hp.v_acc_m, 0.0205));
        assert_eq!(NavHpPosLlh::decode(&p[..35]), None);
    }

    #[test]
    fn reads_the_poll_answer_in_run1() {
        // The one NAV-HPPOSLLH in rx1 of testdata/run1: no fix yet.
        let p: Vec<u8> = [
            0x00, 0x00, 0x00, 0x00, 0xd0, 0x07, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0x98, 0xbd, 0xff, 0xff, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        ]
        .to_vec();
        let hp = NavHpPosLlh::decode(&p).unwrap();
        assert_eq!(hp.itow_ms, 2_000);
        assert!(close(hp.height_msl_m, -17.0));
        assert!(close(hp.h_acc_m, 429_496.729_5));
    }
}
