//! Which receiver this is. Owner: the connect slice.

use super::FrameCx;
use crate::msg::{Message, MonVer};

#[derive(Clone, Debug, Default)]
pub struct DeviceStore {
    pub version: Option<MonVer>,
}

impl DeviceStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        if let Message::MonVer(version) = cx.msg {
            self.version = Some(version.clone());
        }
    }

    /// The module name, such as "ZED-F9P", when the receiver sent MON-VER.
    pub fn module(&self) -> Option<&str> {
        self.version.as_ref()?.extension("MOD")
    }
}
