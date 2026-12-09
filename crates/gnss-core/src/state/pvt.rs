//! The newest position, velocity, and time. Owner: the PVT slice.

use super::FrameCx;
use crate::msg::{Message, NavHpPosLlh, NavPvt};

#[derive(Clone, Debug, Default)]
pub struct PvtStore {
    pub pvt: Option<NavPvt>,
    pub high_precision: Option<NavHpPosLlh>,
}

impl PvtStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        match cx.msg {
            Message::NavPvt(pvt) => self.pvt = Some(pvt.clone()),
            Message::NavHpPosLlh(hp) => self.high_precision = Some(hp.clone()),
            _ => {}
        }
    }
}
