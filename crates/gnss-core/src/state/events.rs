//! Moments the replay timeline marks: the fix comes or goes, and a jamming
//! or spoofing alert starts, changes, or ends. Owner: the replay slice.
//!
//! [`EventDetector`] finds the events in a stream of frames. The store uses
//! it for the frames seen so far, and the replay index uses it for the whole
//! file, so the timeline can mark events that did not play yet.

use std::sync::Arc;

use super::FrameCx;
use super::security::{Level, SecurityStore};
use crate::msg::Message;
use crate::ring::Ring;
use crate::time::StreamTime;

pub const EVENT_HISTORY: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    FixGained,
    FixLost,
    /// The jamming level changed to or from an alert. The new level.
    Jamming(Level),
    /// The spoofing level changed to or from an alert. The new level.
    Spoofing(Level),
}

impl EventKind {
    pub fn label(self) -> String {
        match self {
            Self::FixGained => "Fix".to_owned(),
            Self::FixLost => "Fix lost".to_owned(),
            Self::Jamming(level) if level.is_alert() => {
                format!("Jamming {}", level.label().to_lowercase())
            }
            Self::Jamming(_) => "Jamming ended".to_owned(),
            Self::Spoofing(level) if level.is_alert() => {
                format!("Spoofing {}", level.label().to_lowercase())
            }
            Self::Spoofing(_) => "Spoofing ended".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub time: StreamTime,
    pub kind: EventKind,
}

/// Finds events in frames, in stream order.
#[derive(Clone, Debug, Default)]
pub struct EventDetector {
    had_fix: bool,
    /// The jamming and spoofing levels, computed as the security panel
    /// computes them. Shared, so that a copy of the state is cheap.
    threats: Arc<SecurityStore>,
}

impl EventDetector {
    /// Calls `on_event` for each event that this frame starts.
    pub fn apply(&mut self, cx: &FrameCx, mut on_event: impl FnMut(EventKind)) {
        match cx.msg {
            Message::NavPvt(pvt) => {
                if pvt.gnss_fix_ok != self.had_fix {
                    self.had_fix = pvt.gnss_fix_ok;
                    on_event(if pvt.gnss_fix_ok {
                        EventKind::FixGained
                    } else {
                        EventKind::FixLost
                    });
                }
            }
            Message::SecSig(_)
            | Message::SecSigLog(_)
            | Message::NavStatus(_)
            | Message::MonRf(_) => {
                let threats = Arc::make_mut(&mut self.threats);
                let before = (threats.jamming, threats.spoofing);
                threats.apply(cx);
                // A change between two quiet levels, such as "No data" to
                // "Not detected" at the first message, is not worth a mark.
                let marks =
                    |old: Level, new: Level| old != new && (old.is_alert() || new.is_alert());
                if marks(before.0, threats.jamming) {
                    on_event(EventKind::Jamming(threats.jamming));
                }
                if marks(before.1, threats.spoofing) {
                    on_event(EventKind::Spoofing(threats.spoofing));
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Debug)]
pub struct EventStore {
    pub events: Ring<Event>,
    detector: EventDetector,
}

impl Default for EventStore {
    fn default() -> Self {
        Self {
            events: Ring::new(EVENT_HISTORY),
            detector: EventDetector::default(),
        }
    }
}

impl EventStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        let events = &mut self.events;
        self.detector.apply(cx, |kind| {
            events.push(Event {
                time: cx.time,
                kind,
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Frame, Protocol};
    use crate::msg::{NavStatus, SecSig};

    fn apply(store: &mut EventStore, ms: i64, msg: Message) {
        let frame = Frame {
            protocol: Protocol::Nmea,
            offset: 0,
            bytes: Vec::new().into(),
        };
        store.apply(&FrameCx {
            time: StreamTime(ms),
            frame: &frame,
            msg: &msg,
        });
    }

    /// SEC-SIG version 2 with both detectors on.
    fn sec_sig(jam_state: u8, spoof_state: u8) -> Message {
        let flags = 0b1001 | jam_state << 1 | spoof_state << 4;
        Message::SecSig(SecSig::decode(&[2, flags, 0, 0]).unwrap())
    }

    fn nav_status(spoof_det: u8) -> Message {
        let mut p = [0u8; 16];
        p[7] = spoof_det << 3;
        Message::NavStatus(NavStatus::decode(&p).unwrap())
    }

    #[test]
    fn marks_the_start_change_and_end_of_alerts_but_not_quiet_changes() {
        let mut store = EventStore::default();
        // No data to "not detected": no mark.
        apply(&mut store, 1_000, sec_sig(1, 1));
        apply(&mut store, 2_000, sec_sig(2, 1)); // jamming indicated
        apply(&mut store, 3_000, sec_sig(2, 2)); // spoofing indicated
        apply(&mut store, 4_000, sec_sig(2, 3)); // spoofing affirmed
        apply(&mut store, 5_000, nav_status(2)); // the worse level stays
        // Jamming ends; NAV-STATUS still indicates spoofing.
        apply(&mut store, 6_000, sec_sig(1, 1));
        apply(&mut store, 7_000, nav_status(1)); // spoofing ends
        apply(&mut store, 8_000, sec_sig(0, 0)); // unknown: still quiet

        let events: Vec<_> = store
            .events
            .iter()
            .map(|e| (e.time.millis(), e.kind))
            .collect();
        assert_eq!(
            events,
            vec![
                (2_000, EventKind::Jamming(Level::Warning)),
                (3_000, EventKind::Spoofing(Level::Warning)),
                (4_000, EventKind::Spoofing(Level::Critical)),
                (6_000, EventKind::Jamming(Level::Clear)),
                (6_000, EventKind::Spoofing(Level::Warning)),
                (7_000, EventKind::Spoofing(Level::Clear)),
            ]
        );
        assert_eq!(events[2].1.label(), "Spoofing critical");
        assert_eq!(events[3].1.label(), "Jamming ended");
    }
}
