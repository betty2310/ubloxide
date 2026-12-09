//! Which receiver this is. Owner: the connect slice.

use std::sync::Arc;

use super::FrameCx;
use crate::msg::{Message, MonVer};

#[derive(Clone, Debug, Default)]
pub struct DeviceStore {
    /// The newest MON-VER. In an `Arc`, because the state is copied 20
    /// times per second and this does not change.
    pub version: Option<Arc<MonVer>>,
}

impl DeviceStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        if let Message::MonVer(version) = cx.msg
            && self.version.as_deref() != Some(version)
        {
            self.version = Some(Arc::new(version.clone()));
        }
    }

    /// The module name, such as "ZED-F9P", when the receiver sent MON-VER.
    pub fn module(&self) -> Option<&str> {
        self.version.as_ref()?.module()
    }

    /// The module and firmware, such as "ZED-F9P HPG 1.51", when the
    /// receiver sent MON-VER.
    pub fn identity(&self) -> Option<String> {
        Some(self.version.as_ref()?.identity())
    }
}
