//! What the shell shows about each receiver next to its name, so that a
//! problem in a receiver that is not on screen stays visible.
//!
//! A JAM or SPOOF mark shows only when a detector indicates an attack, so
//! the bar stays quiet in normal use.

use gnss_core::msg::{CarrierSolution, NavPvt};
use gnss_core::state::security::Level;
use gnss_link::{LinkState, Snapshot};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// Such as "3D", "RTK fixed", or "No fix". None before the first NAV-PVT.
    pub fix: Option<&'static str>,
    pub has_fix: bool,
    pub recording: bool,
    pub jamming: Level,
    pub spoofing: Level,
    /// Why the link does not deliver data, when it does not.
    pub problem: Option<String>,
}

impl Summary {
    /// True when jamming or spoofing is indicated. Cheap: the shell calls it
    /// for each receiver to decide whether to list it in the status bar.
    pub fn has_security_alert(&self) -> bool {
        self.jamming.is_alert() || self.spoofing.is_alert()
    }
}

pub fn summarize(snapshot: &Snapshot) -> Summary {
    let pvt = snapshot.state.pvt.pvt.as_ref();
    Summary {
        fix: pvt.map(fix_label),
        has_fix: pvt.is_some_and(|pvt| pvt.gnss_fix_ok),
        recording: snapshot.link.recording.is_some(),
        jamming: snapshot.state.security.jamming,
        spoofing: snapshot.state.security.spoofing,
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

/// The theme color of a security level. Panels use the same colors.
pub fn level_color(level: Level, cx: &App) -> Hsla {
    let theme = cx.theme();
    match level {
        Level::Critical => theme.danger,
        Level::Warning => theme.warning,
        Level::Clear => theme.success,
        Level::NoData | Level::Off | Level::Unknown => theme.muted_foreground,
    }
}

/// "JAM" or "SPOOF" when that threat is indicated, else nothing.
fn alert_mark(name: &'static str, level: Level, cx: &App) -> Option<Div> {
    level
        .is_alert()
        .then(|| div().text_color(level_color(level, cx)).child(name))
}

/// Only the JAM and SPOOF marks. Empty when neither threat is indicated.
pub fn security_marks(summary: &Summary, cx: &App) -> impl IntoElement + use<> {
    h_flex()
        .gap_2()
        .text_xs()
        .children(alert_mark("JAM", summary.jamming, cx))
        .children(alert_mark("SPOOF", summary.spoofing, cx))
}

/// The small marks after the name of a receiver: fix, JAM, SPOOF, REC, and
/// a link problem.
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
                .has_security_alert()
                .then(|| security_marks(summary, cx)),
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
    use gnss_core::state::security::Level;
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

    #[test]
    fn only_an_indicated_threat_is_a_security_alert() {
        let mut snapshot = Snapshot::default();
        let summary = summarize(&snapshot);
        assert_eq!(
            (summary.jamming, summary.spoofing),
            (Level::NoData, Level::NoData)
        );
        assert!(!summary.has_security_alert());

        for (level, alert) in [
            (Level::Off, false),
            (Level::Unknown, false),
            (Level::Clear, false),
            (Level::Warning, true),
            (Level::Critical, true),
        ] {
            snapshot.state.security.spoofing = level;
            assert_eq!(
                summarize(&snapshot).has_security_alert(),
                alert,
                "{level:?}"
            );
        }
        snapshot.state.security.spoofing = Level::Clear;
        snapshot.state.security.jamming = Level::Warning;
        assert!(summarize(&snapshot).has_security_alert());
    }
}
