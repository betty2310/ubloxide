//! The satellites of the newest NAV-SAT, for the sky plot. Owner: the sky
//! and signals slice.

use std::sync::Arc;

use super::FrameCx;
use crate::msg::{Message, SatInfo};

#[derive(Clone, Debug, Default)]
pub struct SkyStore {
    /// Shared, so that a snapshot copies one pointer.
    pub satellites: Arc<[SatInfo]>,
    /// A NAV-SAT arrived. Its list can be empty, when the receiver knows no
    /// satellite.
    pub received: bool,
}

impl SkyStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        if let Message::NavSat(sat) = cx.msg {
            self.satellites = sat.satellites.as_slice().into();
            self.received = true;
        }
    }
}
