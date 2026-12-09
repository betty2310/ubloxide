//! Every message type seen, with its count and its last frame. Owner: the
//! message monitor slice, which adds the rate of each type.

use std::collections::BTreeMap;

use super::FrameCx;
use crate::frame::Frame;
use crate::time::StreamTime;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageStats {
    pub count: u64,
    pub first_seen: StreamTime,
    pub last_seen: StreamTime,
    /// The newest frame of this type. Decode it with
    /// [`msg::decode`](crate::msg::decode) to show its fields.
    pub last: Frame,
}

#[derive(Clone, Debug, Default)]
pub struct MessageStore {
    /// Keyed by [`Frame::name`], so the list is sorted by name.
    types: BTreeMap<String, MessageStats>,
}

impl MessageStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        match self.types.get_mut(&cx.frame.name()) {
            Some(stats) => {
                stats.count += 1;
                stats.last_seen = cx.time;
                stats.last = cx.frame.clone();
            }
            None => {
                let stats = MessageStats {
                    count: 1,
                    first_seen: cx.time,
                    last_seen: cx.time,
                    last: cx.frame.clone(),
                };
                self.types.insert(cx.frame.name(), stats);
            }
        }
    }

    pub fn get(&self, name: &str) -> Option<&MessageStats> {
        self.types.get(name)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &MessageStats)> {
        self.types
            .iter()
            .map(|(name, stats)| (name.as_str(), stats))
    }
}
