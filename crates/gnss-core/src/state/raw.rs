//! The measurements of the newest RXM-RAWX, for the raw measurements table.

use std::sync::Arc;

use super::FrameCx;
use crate::msg::{Message, RxmRawx};

#[derive(Clone, Debug, Default)]
pub struct RawStore {
    /// The newest epoch, shared so that a snapshot copies one pointer. Its
    /// measurements are sorted by constellation, satellite, then signal, so
    /// that the table needs no sort when it draws. None before the first
    /// RXM-RAWX.
    pub epoch: Option<Arc<RxmRawx>>,
}

impl RawStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        if let Message::RxmRawx(raw) = cx.msg {
            let mut epoch = raw.clone();
            epoch
                .measurements
                .sort_by_key(|m| (m.gnss, m.sv_id, m.sig_id));
            self.epoch = Some(Arc::new(epoch));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::FrameReader;
    use crate::msg::{self, Gnss};
    use crate::time::StreamTime;

    // rx1 of run1: 5 minutes of ZED-F9P output at 1 Hz, GPS L1 from an SDR in
    // a shielded box. The expected values come from pyubx2 1.4.2.
    const RX1: &[u8] = include_bytes!("../../../../testdata/run1/rx1_usbmodem11301.ubx");

    /// The store after each RXM-RAWX of rx1.
    fn epochs() -> Vec<Arc<RxmRawx>> {
        let mut store = RawStore::default();
        let mut epochs = Vec::new();
        FrameReader::default().push(RX1, |frame| {
            let msg = msg::decode(&frame);
            store.apply(&FrameCx {
                time: StreamTime(0),
                frame: &frame,
                msg: &msg,
            });
            if let Message::RxmRawx(_) = msg {
                epochs.push(store.epoch.clone().expect("an epoch after RXM-RAWX"));
            }
        });
        epochs
    }

    #[test]
    fn keeps_the_sorted_measurements_of_the_newest_rxm_rawx_of_a_recording() {
        assert!(RawStore::default().epoch.is_none());
        let epochs = epochs();
        assert_eq!(epochs.len(), 346);

        // The first epoch, before the receiver knows the time: week 0 and no
        // measurement.
        assert_eq!((epochs[0].rcv_tow_s, epochs[0].week), (1.0, 0));
        assert!(epochs[0].measurements.is_empty());

        // The 200th epoch: 9 GPS L1C/A signals, in the order G2, G10, G12, ...
        let e = &epochs[199];
        assert_eq!((e.rcv_tow_s, e.week, e.leap_s), (86_577.989, 2448, 18));
        assert!(e.leap_sec_known && !e.clk_reset);
        let labels: Vec<_> = e.measurements.iter().map(|m| m.label()).collect();
        assert_eq!(
            labels,
            ["G2", "G10", "G12", "G13", "G23", "G25", "G28", "G31", "G32"]
        );
        assert!(
            e.measurements
                .iter()
                .all(|m| m.gnss == Gnss::Gps && m.signal_name() == "L1C/A")
        );

        // G10 is the 9th block of the message.
        let g10 = &e.measurements[1];
        assert_eq!(g10.pr_m, 16_936_381.283_760_27);
        assert_eq!(g10.cp_cycles, 89_001_315.062_805_41);
        assert_eq!(g10.doppler_hz, -1642.8137);
        assert_eq!((g10.locktime_ms, g10.cno_dbhz), (6180, 52));
        assert_eq!((g10.pr_std, g10.cp_std, g10.do_std), (9, 11, 9));
        assert_eq!(g10.track.text(), "PR CP ½ -½");

        let g28 = &e.measurements[6];
        assert_eq!(g28.pr_m, 17_465_049.679_633_35);
        assert_eq!((g28.locktime_ms, g28.cno_dbhz), (26_540, 49));
        assert_eq!(g28.track.text(), "PR CP ½");
    }
}
