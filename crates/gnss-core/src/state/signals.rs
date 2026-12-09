//! The signals of the newest NAV-SIG, for the C/N0 bars. Owner: the sky and
//! signals slice.

use std::sync::Arc;

use super::FrameCx;
use crate::msg::Message;
use crate::msg::nav_sig::SigInfo;

#[derive(Clone, Debug, Default)]
pub struct SignalStore {
    /// Shared, so that a snapshot copies one pointer. In the order of the
    /// message: by constellation, then satellite, then signal.
    pub signals: Arc<[SigInfo]>,
    /// A NAV-SIG arrived. Its list can be empty, when the receiver tracks no
    /// signal.
    pub received: bool,
}

impl SignalStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        if let Message::NavSig(sig) = cx.msg {
            self.signals = sig.signals.as_slice().into();
            self.received = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::FrameReader;
    use crate::msg::nav_sig::SignalQuality;
    use crate::msg::{self, Gnss};
    use crate::time::StreamTime;

    // rx2 of run1: 5 minutes of ZED-F9P output at 1 Hz, GPS L1 from an SDR in
    // a shielded box. Expected values come from a separate Python decoder.
    const RX2: &[u8] = include_bytes!("../../../../testdata/run1/rx2_usbmodem21301.ubx");

    /// The store after each NAV-SIG of rx2.
    fn stores_after_each_nav_sig() -> Vec<SignalStore> {
        let mut store = SignalStore::default();
        let mut stores = Vec::new();
        FrameReader::default().push(RX2, |frame| {
            let msg = msg::decode(&frame);
            assert!(!matches!(msg, Message::Malformed), "{}", frame.name());
            store.apply(&FrameCx {
                time: StreamTime(0),
                frame: &frame,
                msg: &msg,
            });
            if matches!(msg, Message::NavSig(_)) {
                stores.push(store.clone());
            }
        });
        stores
    }

    #[test]
    fn keeps_the_signals_of_the_newest_nav_sig_of_a_recording() {
        assert!(!SignalStore::default().received);
        let stores = stores_after_each_nav_sig();
        assert_eq!(stores.len(), 345);

        // The first NAV-SIG, before the receiver tracks a signal, has no
        // signal block. The store still records that it arrived.
        assert!(stores[0].received);
        assert!(stores[0].signals.is_empty());

        // The 200th NAV-SIG, during the 3D fix: 5 GPS L1 signals in use, and
        // 3 tracked L1 signals rejected with a residual near 380 m.
        let signals = &stores[199].signals;
        assert_eq!(signals.len(), 24);
        let used: Vec<_> = signals
            .iter()
            .filter(|sig| sig.used)
            .map(|sig| sig.label())
            .collect();
        assert_eq!(used, ["G2", "G12", "G25", "G28", "G32"]);

        let g10 = &signals[2];
        assert_eq!(
            (g10.gnss, g10.sv_id, g10.signal_name().as_str()),
            (Gnss::Gps, 10, "L1C/A")
        );
        assert_eq!(
            (g10.cno_dbhz, g10.quality),
            (49, SignalQuality::CarrierLocked)
        );
        assert!(!g10.used);
        assert!((g10.pr_residual_m - 392.0).abs() < 1e-3);

        let g10_l2 = &signals[3];
        assert_eq!(g10_l2.signal_name(), "L2 CM");
        assert_eq!(
            (g10_l2.cno_dbhz, g10_l2.quality),
            (0, SignalQuality::Searching)
        );

        let s127 = &signals[18];
        assert_eq!(
            (s127.label().as_str(), s127.signal_name().as_str()),
            ("S127", "L1C/A")
        );
        assert_eq!((s127.cno_dbhz, s127.quality), (30, SignalQuality::Unusable));

        // At the end the fix is lost, and no signal is in use.
        let last = &stores[344].signals;
        assert_eq!(last.len(), 22);
        assert!(last.iter().all(|sig| !sig.used));
        assert_eq!(last[21].label(), "J1");
    }
}
