//! The newest position, velocity, and time. Owner: the PVT slice.

use super::FrameCx;
use crate::msg::{Message, NavHpPosLlh, NavPvt};

#[derive(Clone, Debug, Default)]
pub struct PvtStore {
    pub pvt: Option<NavPvt>,
    pub high_precision: Option<NavHpPosLlh>,
    /// The iTOW of the NAV-PVT before the newest one.
    previous_pvt_itow: Option<u32>,
}

/// The position to show, from the best message of the newest epoch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub lat_deg: f64,
    pub lon_deg: f64,
    /// Height above the ellipsoid.
    pub height_m: f64,
    /// Height above mean sea level.
    pub height_msl_m: f64,
    pub h_acc_m: f64,
    pub v_acc_m: f64,
    /// True when the values come from NAV-HPPOSLLH.
    pub high_precision: bool,
    /// The receiver marks the position as not valid.
    pub invalid: bool,
}

impl PvtStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        match cx.msg {
            Message::NavPvt(pvt) => {
                self.previous_pvt_itow = self.pvt.as_ref().map(|old| old.itow_ms);
                self.pvt = Some(pvt.clone());
            }
            Message::NavHpPosLlh(hp) => self.high_precision = Some(hp.clone()),
            _ => {}
        }
    }

    /// The NAV-HPPOSLLH position when it is from the epoch of the newest
    /// NAV-PVT, else the NAV-PVT position. The previous epoch also counts,
    /// because the receiver can send NAV-HPPOSLLH after NAV-PVT; without it
    /// the value would change precision for a moment in each epoch.
    pub fn position(&self) -> Option<Position> {
        let pvt = self.pvt.as_ref()?;
        let current = |hp: &&NavHpPosLlh| {
            hp.itow_ms == pvt.itow_ms || Some(hp.itow_ms) == self.previous_pvt_itow
        };
        Some(match self.high_precision.as_ref().filter(current) {
            Some(hp) => Position {
                lat_deg: hp.lat_deg,
                lon_deg: hp.lon_deg,
                height_m: hp.height_m,
                height_msl_m: hp.height_msl_m,
                h_acc_m: hp.h_acc_m,
                v_acc_m: hp.v_acc_m,
                high_precision: true,
                invalid: hp.invalid_llh,
            },
            None => Position {
                lat_deg: pvt.lat_deg,
                lon_deg: pvt.lon_deg,
                height_m: pvt.height_m,
                height_msl_m: pvt.height_msl_m,
                h_acc_m: pvt.h_acc_m,
                v_acc_m: pvt.v_acc_m,
                high_precision: false,
                invalid: pvt.invalid_llh,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::FrameReader;
    use crate::msg;
    use crate::time::StreamTime;

    const RX1: &[u8] = include_bytes!("../../../../testdata/run1/rx1_usbmodem11301.ubx");

    fn feed(store: &mut PvtStore, bytes: &[u8]) {
        FrameReader::default().push(bytes, |frame| {
            let msg = msg::decode(&frame);
            store.apply(&FrameCx {
                time: StreamTime::ZERO,
                frame: &frame,
                msg: &msg,
            });
        });
    }

    fn ubx(id: u8, payload: &[u8]) -> Vec<u8> {
        let mut frame = vec![0xB5, 0x62, 0x01, id];
        frame.extend_from_slice(&(payload.len() as u16).to_le_bytes());
        frame.extend_from_slice(payload);
        let (mut a, mut b) = (0_u8, 0_u8);
        for &byte in &frame[2..] {
            a = a.wrapping_add(byte);
            b = b.wrapping_add(a);
        }
        frame.extend_from_slice(&[a, b]);
        frame
    }

    fn pvt(itow_ms: u32, lat_e7: i32) -> Vec<u8> {
        let mut p = vec![0_u8; 92];
        p[0..4].copy_from_slice(&itow_ms.to_le_bytes());
        p[28..32].copy_from_slice(&lat_e7.to_le_bytes());
        ubx(0x07, &p)
    }

    fn hp(itow_ms: u32, lat_e7: i32, lat_hp: i8) -> Vec<u8> {
        let mut p = vec![0_u8; 36];
        p[4..8].copy_from_slice(&itow_ms.to_le_bytes());
        p[12..16].copy_from_slice(&lat_e7.to_le_bytes());
        p[25] = lat_hp as u8;
        ubx(0x14, &p)
    }

    #[test]
    fn uses_the_high_precision_position_of_the_same_epoch() {
        let mut store = PvtStore::default();
        assert_eq!(store.position(), None);

        // NAV-HPPOSLLH before NAV-PVT in an epoch.
        feed(&mut store, &hp(1_000, 210_045_024, 7));
        feed(&mut store, &pvt(1_000, 210_045_024));
        let position = store.position().unwrap();
        assert!(position.high_precision);
        assert!((position.lat_deg - 21.004_502_407).abs() < 1e-12);

        // NAV-HPPOSLLH after NAV-PVT: the previous epoch still counts.
        feed(&mut store, &pvt(2_000, 210_045_030));
        assert!(store.position().unwrap().high_precision);
        feed(&mut store, &hp(2_000, 210_045_030, -3));
        let position = store.position().unwrap();
        assert!((position.lat_deg - 21.004_502_997).abs() < 1e-12);

        // NAV-HPPOSLLH stopped: after one more epoch it is too old.
        feed(&mut store, &pvt(3_000, 210_045_040));
        feed(&mut store, &pvt(4_000, 210_045_050));
        let position = store.position().unwrap();
        assert!(!position.high_precision);
        assert!((position.lat_deg - 21.004_505_0).abs() < 1e-12);
    }

    #[test]
    fn does_not_show_the_old_poll_answer_of_run1() {
        // rx1 has one NAV-HPPOSLLH, at iTOW 2000 in the first epoch, and
        // then 345 NAV-PVT with no NAV-HPPOSLLH.
        let mut store = PvtStore::default();
        feed(&mut store, RX1);
        assert_eq!(store.high_precision.as_ref().unwrap().itow_ms, 2_000);
        let position = store.position().unwrap();
        assert!(!position.high_precision);
        assert_eq!(position.lat_deg, store.pvt.as_ref().unwrap().lat_deg);
    }
}
