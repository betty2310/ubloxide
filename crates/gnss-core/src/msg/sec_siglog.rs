//! UBX-SEC-SIGLOG (0x27 0x10): the log of the last 16 security events.
//!
//! The layout depends on the version byte, which is payload byte 0. Version
//! 0 (HPG L1L5 1.40) and version 1 (HPG 1.51, LAP 1.30) have the same
//! offsets, but the detection types 4 and 5 mean different things:
//!
//! | detectionType | version 0 | version 1 |
//! |---|---|---|
//! | 4 | broadband jamming | jamming indicated |
//! | 5 | narrowband jamming | authentication failed |
//! | 6 | not defined | replayed signals |
//!
//! A receiver restart clears the log. Other versions keep their raw bytes.

use super::bytes::u32_at;
use super::{Describe, Field};

/// What the receiver detected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detection {
    SimulatedSignal,
    AbnormalSignal,
    InsGnssMismatch,
    AbruptChange,
    /// Version 0, type 4 (deprecated in that version).
    BroadbandJamming,
    /// Version 0, type 5 (deprecated in that version).
    NarrowbandJamming,
    /// Version 1, type 4.
    JammingIndicated,
    /// Version 1, type 5.
    AuthenticationFailed,
    /// Version 1, type 6.
    ReplayedSignals,
    /// A type the interface description of this version does not define.
    Reserved(u8),
}

impl Detection {
    fn from_code(version: u8, code: u8) -> Self {
        match (version, code) {
            (_, 0) => Self::SimulatedSignal,
            (_, 1) => Self::AbnormalSignal,
            (_, 2) => Self::InsGnssMismatch,
            (_, 3) => Self::AbruptChange,
            (0, 4) => Self::BroadbandJamming,
            (0, 5) => Self::NarrowbandJamming,
            (1, 4) => Self::JammingIndicated,
            (1, 5) => Self::AuthenticationFailed,
            (1, 6) => Self::ReplayedSignals,
            (_, other) => Self::Reserved(other),
        }
    }

    /// True for a jamming detection, false for a spoofing or authentication
    /// detection.
    pub fn is_jamming(self) -> bool {
        matches!(
            self,
            Self::BroadbandJamming | Self::NarrowbandJamming | Self::JammingIndicated
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SimulatedSignal => "Simulated signal",
            Self::AbnormalSignal => "Abnormal signal",
            Self::InsGnssMismatch => "INS/GNSS mismatch",
            Self::AbruptChange => "Abrupt change in GNSS signal",
            Self::BroadbandJamming => "Broadband jamming",
            Self::NarrowbandJamming => "Narrowband jamming",
            Self::JammingIndicated => "Jamming indicated",
            Self::AuthenticationFailed => "Authentication failed",
            Self::ReplayedSignals => "Replayed signals",
            Self::Reserved(_) => "Reserved type",
        }
    }
}

/// What happened to the indication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Started,
    Stopped,
    Triggered,
    TimedOut,
    Reserved(u8),
}

impl EventKind {
    fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Started,
            1 => Self::Stopped,
            2 => Self::Triggered,
            3 => Self::TimedOut,
            other => Self::Reserved(other),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Stopped => "stopped",
            Self::Triggered => "triggered",
            Self::TimedOut => "timed out",
            Self::Reserved(_) => "reserved event",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogEvent {
    /// Seconds since the event. None means more than 45 days.
    pub seconds_ago: Option<u32>,
    pub detection: Detection,
    pub kind: EventKind,
    /// The raw detectionType byte, for the message monitor.
    pub detection_code: u8,
}

impl LogEvent {
    /// Such as "Jamming indicated started, 12 s ago".
    pub fn text(&self) -> String {
        let ago = match self.seconds_ago {
            Some(seconds) => format!("{seconds} s ago"),
            None => "more than 45 days ago".to_owned(),
        };
        format!("{} {}, {ago}", self.detection.label(), self.kind.label())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecSigLog {
    /// Version 0 or 1, in the order of the message.
    Decoded { version: u8, events: Vec<LogEvent> },
    /// A version this decoder does not know. A view shows the raw bytes and
    /// a warning for it, never a guessed value.
    Unsupported { version: u8, raw: Vec<u8> },
}

impl SecSigLog {
    pub fn decode(p: &[u8]) -> Option<Self> {
        const HEADER: usize = 8;
        const BLOCK: usize = 8;
        let &version = p.first()?;
        if version > 1 {
            return Some(Self::Unsupported {
                version,
                raw: p.to_vec(),
            });
        }
        let count = usize::from(*p.get(1)?);
        if p.len() < HEADER + count * BLOCK {
            return None;
        }
        let events = (0..count)
            .map(|n| {
                let at = HEADER + n * BLOCK;
                let elapsed = u32_at(p, at);
                LogEvent {
                    seconds_ago: (elapsed != u32::MAX).then_some(elapsed),
                    detection: Detection::from_code(version, p[at + 4]),
                    kind: EventKind::from_code(p[at + 5]),
                    detection_code: p[at + 4],
                }
            })
            .collect();
        Some(Self::Decoded { version, events })
    }
}

impl Describe for SecSigLog {
    fn fields(&self) -> Vec<Field> {
        match self {
            Self::Decoded { version, events } => {
                let mut fields = vec![
                    Field::new("version", version),
                    Field::new("numEvents", events.len()),
                ];
                fields.extend(events.iter().map(|event| {
                    Field::new(
                        "event",
                        format!("{} (type {})", event.text(), event.detection_code),
                    )
                }));
                fields
            }
            Self::Unsupported { version, .. } => {
                vec![Field::new("version", format!("{version} (no decoder)"))]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(version: u8, events: &[(u32, u8, u8)]) -> Vec<u8> {
        let mut p = vec![version, events.len() as u8, 0, 0, 0, 0, 0, 0];
        for &(elapsed, detection, kind) in events {
            p.extend(elapsed.to_le_bytes());
            p.extend([detection, kind, 0, 0]);
        }
        p
    }

    fn events(p: &[u8]) -> Vec<(Option<u32>, Detection, EventKind)> {
        match SecSigLog::decode(p) {
            Some(SecSigLog::Decoded { events, .. }) => events
                .iter()
                .map(|e| (e.seconds_ago, e.detection, e.kind))
                .collect(),
            other => panic!("not decoded: {other:?}"),
        }
    }

    // The same bytes, types 4, 5, and 6, read as each version.
    // Version 0: HPG L1L5 1.40, 3.18.2. Version 1: HPG 1.51, 3.18.3.
    #[test]
    fn types_4_to_6_depend_on_the_version() {
        let entries = [(12, 4, 0), (u32::MAX, 5, 3), (7, 6, 2)];
        assert_eq!(
            events(&log(0, &entries)),
            vec![
                (Some(12), Detection::BroadbandJamming, EventKind::Started),
                (None, Detection::NarrowbandJamming, EventKind::TimedOut),
                (Some(7), Detection::Reserved(6), EventKind::Triggered),
            ]
        );
        assert_eq!(
            events(&log(1, &entries)),
            vec![
                (Some(12), Detection::JammingIndicated, EventKind::Started),
                (None, Detection::AuthenticationFailed, EventKind::TimedOut),
                (Some(7), Detection::ReplayedSignals, EventKind::Triggered),
            ]
        );
        assert!(Detection::BroadbandJamming.is_jamming());
        assert!(!Detection::AuthenticationFailed.is_jamming());
    }

    #[test]
    fn reads_the_shared_types_and_rejects_a_short_list() {
        let p = log(1, &[(300, 0, 0), (299, 3, 1), (1, 9, 7)]);
        assert_eq!(
            events(&p),
            vec![
                (Some(300), Detection::SimulatedSignal, EventKind::Started),
                (Some(299), Detection::AbruptChange, EventKind::Stopped),
                (Some(1), Detection::Reserved(9), EventKind::Reserved(7)),
            ]
        );
        assert_eq!(SecSigLog::decode(&p[..p.len() - 1]), None);
        // The empty log that rx1 of run1 sends (HPG 1.51).
        assert_eq!(events(&[1, 0, 0, 0, 7, 8, 0, 0]), vec![]);
    }

    #[test]
    fn keeps_the_raw_bytes_of_an_unknown_version() {
        let p = log(2, &[(5, 4, 0)]);
        assert_eq!(
            SecSigLog::decode(&p),
            Some(SecSigLog::Unsupported {
                version: 2,
                raw: p.clone()
            })
        );
    }
}
