//! Position, velocity, and time. Owner: the PVT slice.
//!
//! Stub: lists the fields of the newest NAV-PVT.

use gnss_core::msg::Describe as _;
use gpui_kit::*;

use super::redraw_on_snapshot;
use crate::app::receiver::Receiver;
use crate::widgets::layout::{field_table, heading, panel_body, placeholder};

pub struct PvtPanel {
    receiver: Entity<Receiver>,
    _redraw: Subscription,
}

impl PvtPanel {
    pub fn new(receiver: Entity<Receiver>, cx: &mut Context<Self>) -> Self {
        Self {
            _redraw: redraw_on_snapshot(&receiver, cx),
            receiver,
        }
    }
}

impl Render for PvtPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.receiver.read(cx).snapshot().clone();
        let Some(pvt) = &snapshot.state.pvt.pvt else {
            return panel_body().child(placeholder("No NAV-PVT message yet.", cx));
        };
        let rows = pvt
            .fields()
            .into_iter()
            .map(|field| (field.name.into(), field.value.into()));
        panel_body()
            .child(heading("Position, velocity, and time (NAV-PVT)", cx))
            .child(field_table(rows, cx))
    }
}
