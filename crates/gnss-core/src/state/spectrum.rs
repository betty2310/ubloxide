//! The spectrum of each RF band from MON-SPAN. Owner: the spectrum slice,
//! which adds max-hold, the average, and the waterfall rows.

use std::sync::Arc;

use super::FrameCx;
use crate::msg::{Message, MonSpan};

#[derive(Clone, Debug, Default)]
pub struct SpectrumStore {
    /// Shared, because a spectrum is large and the state is copied often.
    pub latest: Option<Arc<MonSpan>>,
    /// How many MON-SPAN messages arrived.
    pub updates: u64,
}

impl SpectrumStore {
    pub fn apply(&mut self, cx: &FrameCx) {
        if let Message::MonSpan(span) = cx.msg {
            self.latest = Some(Arc::new(span.clone()));
            self.updates += 1;
        }
    }
}
