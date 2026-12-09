//! What the bar above the tabs says about each receiver, so that a problem
//! in a hidden tab is visible.
//!
//! The security slice adds the jamming and spoofing state here.

use gnss_core::msg::{CarrierSolution, NavPvt};
use gnss_link::{LinkState, Snapshot};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// Such as "3D", "RTK fixed", or "No fix". None before the first NAV-PVT.
    pub fix: Option<&'static str>,
    pub has_fix: bool,
    pub recording: bool,
    /// Why the link does not deliver data, when it does not.
    pub problem: Option<String>,
}

pub fn summarize(snapshot: &Snapshot) -> Summary {
    let pvt = snapshot.state.pvt.pvt.as_ref();
    Summary {
        fix: pvt.map(fix_label),
        has_fix: pvt.is_some_and(|pvt| pvt.gnss_fix_ok),
        recording: snapshot.link.recording.is_some(),
        problem: match &snapshot.link.state {
            LinkState::Failed(why) => Some(why.clone()),
            LinkState::Connecting | LinkState::Open | LinkState::Ended => {
                snapshot.link.recording_error.clone()
            }
        },
    }
}

/// The RTK state when there is one, else the fix type. A fix that the
/// receiver does not trust (`gnssFixOK` is 0) counts as no fix.
fn fix_label(pvt: &NavPvt) -> &'static str {
    match (pvt.gnss_fix_ok, pvt.carrier) {
        (false, _) => "No fix",
        (true, CarrierSolution::None) => pvt.fix_type.label(),
        (true, carrier) => carrier.label(),
    }
}

/// The small marks after the name of a receiver tab.
pub fn badges(summary: &Summary, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let fix_color = if summary.has_fix {
        theme.success
    } else {
        theme.muted_foreground
    };
    h_flex()
        .gap_2()
        .pl_2()
        .text_xs()
        .children(
            summary
                .fix
                .map(|fix| div().text_color(fix_color).child(fix)),
        )
        .children(
            summary
                .recording
                .then(|| div().text_color(theme.danger).child("REC")),
        )
        .children(
            summary
                .problem
                .is_some()
                .then(|| div().text_color(theme.warning).child("!")),
        )
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: it brings in GPUI's `test` macro, which then
    // shadows `#[test]`.
    use super::{fix_label, summarize};
    use gnss_core::msg::{CarrierSolution, FixType, NavPvt};
    use gnss_link::{LinkState, Snapshot};

    fn pvt(fix_type: FixType, gnss_fix_ok: bool, carrier: CarrierSolution) -> NavPvt {
        NavPvt {
            fix_type,
            gnss_fix_ok,
            carrier,
            ..NavPvt::default()
        }
    }

    #[test]
    fn shows_the_rtk_state_before_the_fix_type_and_no_fix_when_not_ok() {
        assert_eq!(
            fix_label(&pvt(FixType::Fix3D, true, CarrierSolution::None)),
            "3D"
        );
        assert_eq!(
            fix_label(&pvt(FixType::Fix3D, true, CarrierSolution::Float)),
            "RTK float"
        );
        assert_eq!(
            fix_label(&pvt(FixType::Fix3D, true, CarrierSolution::Fixed)),
            "RTK fixed"
        );
        assert_eq!(
            fix_label(&pvt(FixType::Fix3D, false, CarrierSolution::Fixed)),
            "No fix"
        );

        let mut snapshot = Snapshot::default();
        assert_eq!(summarize(&snapshot).fix, None);
        snapshot.link.state = LinkState::Failed("The port is busy.".into());
        assert_eq!(
            summarize(&snapshot).problem.as_deref(),
            Some("The port is busy.")
        );
    }
}
