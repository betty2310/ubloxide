//! Jamming and spoofing state from SEC-SIG, SEC-SIGLOG, NAV-STATUS, and
//! MON-RF. Owner: the security slice.
//!
//! The store keeps the newest message of each type, and it combines them
//! into one jamming level and one spoofing level. When two messages
//! disagree, the worse level wins: a missed attack costs more than a false
//! mark. Each change of a level goes into `changes`, which the timeline and
//! the charts can mark.

use super::FrameCx;
use crate::msg::mon_rf::RfBlock;
use crate::msg::nav_status::SpoofDetState;
use crate::msg::sec_sig::{JamState, SigSecurity, SpoofState};
use crate::msg::{Message, MonRf, NavStatus, SecSig, SecSigLog};
use crate::ring::Ring;
use crate::time::StreamTime;

pub const CHANGE_HISTORY: usize = 500;

/// How bad one threat is, worst last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// No message that reports this threat arrived.
    #[default]
    NoData,
    /// The receiver's detector is off.
    Off,
    /// The detector is on but cannot judge yet, or the value is reserved.
    Unknown,
    Clear,
    /// Indicated, such as "jamming indicated but fix OK".
    Warning,
    /// Jamming with no fix, spoofing affirmed, or multiple spoofing
    /// indications.
    Critical,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Self::NoData => "No data",
            Self::Off => "Detector off",
            Self::Unknown => "Unknown",
            Self::Clear => "Not detected",
            Self::Warning => "Indicated",
            Self::Critical => "Critical",
        }
    }

    pub fn is_alert(self) -> bool {
        self >= Self::Warning
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threat {
    Jamming,
    Spoofing,
}

/// A level changed at `time`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelChange {
    pub time: StreamTime,
    pub threat: Threat,
    pub level: Level,
}

#[derive(Clone, Debug)]
pub struct SecurityStore {
    pub sec_sig: Option<SecSig>,
    pub sec_siglog: Option<SecSigLog>,
    pub nav_status: Option<NavStatus>,
    /// When the newest NAV-STATUS came. A receiver with NAV-STATUS off
    /// keeps an old value, such as the poll answer at the start of run1.
    pub nav_status_time: Option<StreamTime>,
    pub mon_rf: Option<MonRf>,
    pub jamming: Level,
    pub spoofing: Level,
    pub changes: Ring<LevelChange>,
}

impl Default for SecurityStore {
    fn default() -> Self {
        Self {
            sec_sig: None,
            sec_siglog: None,
            nav_status: None,
            nav_status_time: None,
            mon_rf: None,
            jamming: Level::NoData,
            spoofing: Level::NoData,
            changes: Ring::new(CHANGE_HISTORY),
        }
    }
}

impl SecurityStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        match cx.msg {
            Message::SecSig(m) => self.sec_sig = Some(m.clone()),
            Message::SecSigLog(m) => self.sec_siglog = Some(m.clone()),
            Message::NavStatus(m) => {
                self.nav_status = Some(m.clone());
                self.nav_status_time = Some(cx.time);
            }
            Message::MonRf(m) => self.mon_rf = Some(m.clone()),
            _ => return,
        }
        let jamming = self.jamming_level();
        let spoofing = self.spoofing_level();
        self.set(cx.time, Threat::Jamming, jamming);
        self.set(cx.time, Threat::Spoofing, spoofing);
    }

    /// When the current level of `threat` started, if it changed since the
    /// first message.
    pub fn since(&self, threat: Threat) -> Option<StreamTime> {
        let change = self.changes.iter().rev().find(|c| c.threat == threat)?;
        Some(change.time)
    }

    fn set(&mut self, time: StreamTime, threat: Threat, level: Level) {
        let current = match threat {
            Threat::Jamming => &mut self.jamming,
            Threat::Spoofing => &mut self.spoofing,
        };
        if *current != level {
            *current = level;
            self.changes.push(LevelChange {
                time,
                threat,
                level,
            });
        }
    }

    /// SEC-SIG when it is decoded, else the deprecated MON-RF flag, which
    /// older firmware still fills.
    fn jamming_level(&self) -> Level {
        match &self.sec_sig {
            Some(SecSig::Decoded { security, .. }) => sig_jamming(security),
            Some(SecSig::Unsupported { .. }) => Level::Unknown,
            None => self.mon_rf.as_ref().map_or(Level::NoData, |rf| {
                rf.blocks.iter().map(rf_jamming).max().unwrap_or_default()
            }),
        }
    }

    fn spoofing_level(&self) -> Level {
        let sig = match &self.sec_sig {
            Some(SecSig::Decoded { security, .. }) => sig_spoofing(security),
            Some(SecSig::Unsupported { .. }) => Level::Unknown,
            None => Level::NoData,
        };
        let status = self
            .nav_status
            .as_ref()
            .map_or(Level::NoData, |s| match s.spoof_det {
                SpoofDetState::Unknown => Level::Unknown,
                SpoofDetState::NotSpoofed => Level::Clear,
                SpoofDetState::Indicated => Level::Warning,
                SpoofDetState::MultipleIndications => Level::Critical,
            });
        sig.max(status)
    }
}

fn jam_level(state: JamState) -> Level {
    match state {
        JamState::Unknown | JamState::Reserved(_) => Level::Unknown,
        JamState::NotJammed => Level::Clear,
        JamState::Warning => Level::Warning,
        JamState::Critical => Level::Critical,
    }
}

fn sig_jamming(security: &SigSecurity) -> Level {
    // A jammed center frequency is an alert even when the summary flag
    // lags behind.
    let level = jam_level(security.jam_state);
    let freq_jammed = security.center_freqs.iter().any(|f| f.jammed);
    match (security.jam_detection, freq_jammed) {
        (false, false) => Level::Off,
        (_, true) => level.max(Level::Warning),
        (true, false) => level,
    }
}

fn sig_spoofing(security: &SigSecurity) -> Level {
    if !security.spoof_detection {
        return Level::Off;
    }
    match security.spoof_state {
        SpoofState::Unknown | SpoofState::Reserved(_) => Level::Unknown,
        SpoofState::NotSpoofed => Level::Clear,
        SpoofState::Indicated => Level::Warning,
        SpoofState::Affirmed => Level::Critical,
    }
}

/// MON-RF reports 0 when the flag is not filled, which says nothing.
fn rf_jamming(block: &RfBlock) -> Level {
    match block.jam_state {
        JamState::Unknown => Level::NoData,
        state => jam_level(state),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::FrameReader;
    use crate::msg;
    use crate::state::ReceiverState;

    fn apply(store: &mut SecurityStore, ms: i64, msg: Message) {
        let frame = crate::frame::Frame {
            protocol: crate::frame::Protocol::Nmea,
            offset: 0,
            bytes: Vec::new().into(),
        };
        store.apply(&FrameCx {
            time: StreamTime(ms),
            frame: &frame,
            msg: &msg,
        });
    }

    fn sec_sig_v2(flags: u8, freqs: &[u32]) -> Message {
        let mut p = vec![2, flags, 0, freqs.len() as u8];
        freqs.iter().for_each(|f| p.extend(f.to_le_bytes()));
        Message::SecSig(SecSig::decode(&p).unwrap())
    }

    fn nav_status(spoof_det: u8) -> Message {
        let mut p = [0u8; 16];
        p[7] = spoof_det << 3;
        Message::NavStatus(NavStatus::decode(&p).unwrap())
    }

    // Both detectors on: jamState and spfState are bits 2..1 and 6..4.
    const ON: u8 = 0b1001;

    #[test]
    fn records_each_level_change_with_its_time() {
        let mut store = SecurityStore::default();
        apply(&mut store, 1_000, sec_sig_v2(ON | 1 << 1 | 1 << 4, &[]));
        assert_eq!(
            (store.jamming, store.spoofing),
            (Level::Clear, Level::Clear)
        );

        // The same state again adds no change.
        apply(&mut store, 2_000, sec_sig_v2(ON | 1 << 1 | 1 << 4, &[]));
        // Jamming indicated, then spoofing affirmed.
        apply(&mut store, 3_000, sec_sig_v2(ON | 2 << 1 | 1 << 4, &[]));
        apply(&mut store, 4_000, sec_sig_v2(ON | 2 << 1 | 3 << 4, &[]));
        assert_eq!(
            (store.jamming, store.spoofing),
            (Level::Warning, Level::Critical)
        );
        let changes: Vec<_> = store
            .changes
            .iter()
            .map(|c| (c.time.millis(), c.threat, c.level))
            .collect();
        assert_eq!(
            changes,
            vec![
                (1_000, Threat::Jamming, Level::Clear),
                (1_000, Threat::Spoofing, Level::Clear),
                (3_000, Threat::Jamming, Level::Warning),
                (4_000, Threat::Spoofing, Level::Critical),
            ]
        );
        assert_eq!(store.since(Threat::Jamming), Some(StreamTime(3_000)));
    }

    #[test]
    fn the_worse_of_sec_sig_and_nav_status_wins() {
        let mut store = SecurityStore::default();
        apply(&mut store, 0, nav_status(2));
        assert_eq!(store.spoofing, Level::Warning);
        // SEC-SIG says no spoofing; NAV-STATUS still says indicated.
        apply(&mut store, 1, sec_sig_v2(ON | 1 << 1 | 1 << 4, &[]));
        assert_eq!(store.spoofing, Level::Warning);
        apply(&mut store, 2, nav_status(1));
        assert_eq!(store.spoofing, Level::Clear);
        assert_eq!(store.jamming, Level::Clear);

        // A jammed center frequency raises the level while jamState says no
        // jamming.
        apply(
            &mut store,
            3,
            sec_sig_v2(ON | 1 << 1 | 1 << 4, &[1_575_420 | 1 << 24]),
        );
        assert_eq!(store.jamming, Level::Warning);
    }

    #[test]
    fn an_unknown_version_and_off_detectors_never_read_as_clear() {
        let mut store = SecurityStore::default();
        apply(&mut store, 0, sec_sig_v2(0, &[]));
        assert_eq!((store.jamming, store.spoofing), (Level::Off, Level::Off));

        let unknown = Message::SecSig(SecSig::decode(&[9, 0x9B, 0, 0]).unwrap());
        apply(&mut store, 1, unknown);
        assert_eq!(
            (store.jamming, store.spoofing),
            (Level::Unknown, Level::Unknown)
        );
    }

    #[test]
    fn old_firmware_without_sec_sig_uses_the_mon_rf_flag() {
        let mut store = SecurityStore::default();
        let mut p = vec![0, 2, 0, 0];
        p.resize(52, 0);
        p[5] = 0; // L1: not filled.
        p[29] = 3; // L2: critical.
        apply(&mut store, 0, Message::MonRf(MonRf::decode(&p).unwrap()));
        assert_eq!(store.jamming, Level::Critical);
    }

    // rx1 of run1: ZED-F9P HPG 1.51 with every message on. Its SEC-SIG is
    // version 2 with flags 0x9B: both detectors on, no jamming, no spoofing.
    #[test]
    fn reads_rx1_of_run1() {
        const RX1: &[u8] = include_bytes!("../../../../testdata/run1/rx1_usbmodem11301.ubx");
        let mut state = ReceiverState::default();
        let mut reader = FrameReader::default();
        reader.push(RX1, |frame| {
            let msg = msg::decode(&frame);
            state.apply(&FrameCx {
                time: StreamTime::ZERO,
                frame: &frame,
                msg: &msg,
            });
        });
        let security = &state.security;
        assert!(matches!(
            security.sec_sig,
            Some(SecSig::Decoded { version: 2, .. })
        ));
        assert_eq!(
            security.sec_siglog,
            Some(SecSigLog::Decoded {
                version: 1,
                events: vec![]
            })
        );
        assert_eq!(
            security.nav_status.as_ref().map(|s| s.spoof_det),
            Some(SpoofDetState::NotSpoofed)
        );
        assert_eq!(security.mon_rf.as_ref().map(|rf| rf.blocks.len()), Some(2));
        assert_eq!(
            (security.jamming, security.spoofing),
            (Level::Clear, Level::Clear)
        );
    }
}
