//! Moments the replay timeline marks. Owner: the replay slice, which adds
//! the changes of the jamming and spoofing flags.

use super::FrameCx;
use crate::msg::Message;
use crate::ring::Ring;
use crate::time::StreamTime;

pub const EVENT_HISTORY: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    FixGained,
    FixLost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub time: StreamTime,
    pub kind: EventKind,
}

#[derive(Clone, Debug)]
pub struct EventStore {
    pub events: Ring<Event>,
    had_fix: bool,
}

impl Default for EventStore {
    fn default() -> Self {
        Self {
            events: Ring::new(EVENT_HISTORY),
            had_fix: false,
        }
    }
}

impl EventStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        let Message::NavPvt(pvt) = cx.msg else {
            return;
        };
        if pvt.gnss_fix_ok != self.had_fix {
            self.had_fix = pvt.gnss_fix_ok;
            let kind = if pvt.gnss_fix_ok {
                EventKind::FixGained
            } else {
                EventKind::FixLost
            };
            self.events.push(Event {
                time: cx.time,
                kind,
            });
        }
    }
}
