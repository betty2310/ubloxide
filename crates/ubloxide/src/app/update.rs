//! Tells the user when a newer release is out. Once a day the app reads the
//! `latest.json` that the release job uploads with the packages, and a
//! button in the title bar names the new version. The app installs nothing:
//! Download opens the package of this system in the browser.

use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::*;
use semver::Version;
use serde_json::{Value, json};

use crate::settings;

/// GitHub sends this link to the newest release that is not a pre-release.
/// It is not the GitHub API, so the API limit of 60 requests an hour for
/// each address does not apply.
const LATEST_URL: &str =
    "https://github.com/betty2310/ubloxide/releases/latest/download/latest.json";
/// The first check waits, so that it does not slow the start.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(5);
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// How long the title bar shows the result of a check by hand.
const RESULT_TIME: Duration = Duration::from_secs(5);

/// The name of the package of this system in `latest.json`.
const ASSET: &str = if cfg!(target_os = "macos") {
    "macos-universal"
} else if cfg!(target_os = "windows") {
    "windows-x86_64"
} else {
    "linux-x86_64"
};

#[derive(Clone, Debug, PartialEq)]
struct Release {
    version: Version,
    notes_url: SharedString,
    /// The package of this system, or the release page when `latest.json`
    /// has no package for it.
    download_url: SharedString,
}

impl Release {
    fn from_json(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let version = Version::parse(value.get("version")?.as_str()?).ok()?;
        let notes_url: SharedString = value.get("notes_url")?.as_str()?.to_owned().into();
        let download_url = value
            .pointer(&format!("/assets/{ASSET}/url"))
            .and_then(Value::as_str)
            .map_or_else(|| notes_url.clone(), |url| url.to_owned().into());
        Some(Self {
            version,
            notes_url,
            download_url,
        })
    }
}

fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml has a semver version")
}

/// Whether the title bar offers `latest`. A check by hand also offers a
/// version that the user skipped.
fn offer(latest: &Version, current: &Version, skipped: Option<&Version>, manual: bool) -> bool {
    latest > current && (manual || skipped != Some(latest))
}

/// Blocks until GitHub answers or the timeout ends.
fn fetch_latest() -> Option<Release> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(REQUEST_TIMEOUT))
        .build()
        .into();
    let mut response = agent.get(LATEST_URL).call().ok()?;
    let text = response.body_mut().read_to_string().ok()?;
    Release::from_json(&text)
}

enum Status {
    Idle,
    Checking,
    Available(Release),
    UpToDate,
    Failed,
}

pub struct Updater {
    status: Status,
    check_automatically: bool,
    skipped: Option<Version>,
    /// False in a measurement, which must not use the network.
    may_poll: bool,
    /// The daily check, while automatic checks are on.
    poll: Option<Task<()>>,
    check: Option<Task<()>>,
    hide_result: Option<Task<()>>,
}

impl Updater {
    pub fn new(may_poll: bool, cx: &mut Context<Self>) -> Self {
        let saved = settings::load_updates().unwrap_or_default();
        let mut this = Self {
            status: Status::Idle,
            check_automatically: saved
                .get("check_automatically")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            skipped: saved
                .get("skipped_version")
                .and_then(Value::as_str)
                .and_then(|text| Version::parse(text).ok()),
            may_poll,
            poll: None,
            check: None,
            hide_result: None,
        };
        this.set_polling(cx);
        this
    }

    fn set_polling(&mut self, cx: &mut Context<Self>) {
        if !(self.may_poll && self.check_automatically) {
            self.poll = None;
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FIRST_CHECK_DELAY).await;
            loop {
                if this
                    .update(cx, |this, cx| this.start_check(false, cx))
                    .is_err()
                {
                    return;
                }
                cx.background_executor().timer(CHECK_INTERVAL).await;
            }
        }));
    }

    fn start_check(&mut self, manual: bool, cx: &mut Context<Self>) {
        if manual {
            self.status = Status::Checking;
            self.hide_result = None;
            cx.notify();
        }
        let fetch = cx.background_spawn(async { fetch_latest() });
        self.check = Some(cx.spawn(async move |this, cx| {
            let latest = fetch.await;
            let _ = this.update(cx, |this, cx| this.finish_check(latest, manual, cx));
        }));
    }

    fn finish_check(&mut self, latest: Option<Release>, manual: bool, cx: &mut Context<Self>) {
        let current = current_version();
        self.status = match latest {
            Some(release) if offer(&release.version, &current, self.skipped.as_ref(), manual) => {
                Status::Available(release)
            }
            Some(_) if manual => Status::UpToDate,
            None if manual => Status::Failed,
            // An automatic check that fails, such as when the computer is
            // offline, says nothing and keeps what the title bar shows.
            None => return,
            Some(_) => Status::Idle,
        };
        if matches!(self.status, Status::UpToDate | Status::Failed) {
            self.hide_result = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(RESULT_TIME).await;
                let _ = this.update(cx, |this, cx| {
                    this.status = Status::Idle;
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    fn skip(&mut self, version: Version, cx: &mut Context<Self>) {
        self.skipped = Some(version);
        self.status = Status::Idle;
        self.save();
        cx.notify();
    }

    fn toggle_automatic(&mut self, cx: &mut Context<Self>) {
        self.check_automatically = !self.check_automatically;
        self.save();
        self.set_polling(cx);
        cx.notify();
    }

    /// A failure only loses the choice for the next run.
    fn save(&self) {
        let _ = settings::save_updates(json!({
            "check_automatically": self.check_automatically,
            "skipped_version": self.skipped.as_ref().map(Version::to_string),
        }));
    }
}

/// The item of the title bar: the button of a new version, or the result of
/// a check by hand. Nothing when there is nothing to say.
pub fn title_bar_item(updater: &Entity<Updater>, cx: &App) -> Option<AnyElement> {
    let text = |text: SharedString| {
        div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(text)
            .into_any_element()
    };
    match &updater.read(cx).status {
        Status::Idle => None,
        Status::Checking => Some(text("Checking for updates…".into())),
        Status::UpToDate => Some(text(
            format!("{} is the latest version", current_version()).into(),
        )),
        Status::Failed => Some(text("Could not check for updates".into())),
        Status::Available(release) => {
            Some(available_button(updater.clone(), release.clone()).into_any_element())
        }
    }
}

fn available_button(updater: Entity<Updater>, release: Release) -> impl IntoElement {
    Button::new("update")
        .ghost()
        .small()
        .icon(IconName::ArrowUp)
        .label(format!("{} available", release.version))
        .tooltip("A new version of ubloxide is out")
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu: PopupMenu, _, _| {
            let Release {
                version,
                notes_url,
                download_url,
            } = release.clone();
            let updater = updater.clone();
            menu.min_w(px(260.))
                .label(format!(
                    "ubloxide {version} is available. You have {}.",
                    current_version()
                ))
                .item(
                    PopupMenuItem::new("Download")
                        .on_click(move |_, _, cx| cx.open_url(&download_url)),
                )
                .item(
                    PopupMenuItem::new("Release notes")
                        .on_click(move |_, _, cx| cx.open_url(&notes_url)),
                )
                .separator()
                .item(
                    PopupMenuItem::new("Skip this version").on_click(move |_, _, cx| {
                        let version = version.clone();
                        updater.update(cx, |updater, cx| updater.skip(version, cx));
                    }),
                )
        })
}

/// The items of the gear menu: the version, a check by hand, and the
/// switch of the daily check.
pub fn menu_items(menu: PopupMenu, updater: &Entity<Updater>, cx: &App) -> PopupMenu {
    let automatic = updater.read(cx).check_automatically;
    let (check, toggle) = (updater.clone(), updater.clone());
    menu.separator()
        .label(format!("ubloxide {}", current_version()))
        .item(
            PopupMenuItem::new("Check for updates").on_click(move |_, _, cx| {
                check.update(cx, |updater, cx| updater.start_check(true, cx));
            }),
        )
        .item(
            PopupMenuItem::new("Check automatically")
                .checked(automatic)
                .on_click(move |_, _, cx| {
                    toggle.update(cx, |updater, cx| updater.toggle_automatic(cx));
                }),
        )
}

#[cfg(test)]
mod tests {
    use semver::Version;

    use super::{ASSET, Release, offer};

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn offers_only_a_newer_version_that_the_user_did_not_skip() {
        let current = version("0.1.9");
        // As text, "0.1.10" sorts before "0.1.9".
        assert!(offer(&version("0.1.10"), &current, None, false));
        assert!(!offer(&version("0.1.9"), &current, None, true));
        assert!(!offer(&version("0.1.8"), &current, None, true));

        let skipped = version("0.1.10");
        assert!(!offer(&skipped, &current, Some(&skipped), false));
        assert!(offer(&skipped, &current, Some(&skipped), true));
        assert!(offer(&version("0.1.11"), &current, Some(&skipped), false));

        // A pre-release is older than its release.
        assert!(offer(
            &version("0.2.0"),
            &version("0.2.0-rc.1"),
            None,
            false
        ));
    }

    #[test]
    fn reads_the_package_of_this_system_or_falls_back_to_the_release_page() {
        let notes = "https://github.com/betty2310/ubloxide/releases/tag/v0.1.5";
        let text = format!(
            r#"{{ "version": "0.1.5", "notes_url": "{notes}",
                 "assets": {{ "{ASSET}": {{ "url": "https://example.com/pkg", "sha256": "ab" }} }} }}"#
        );
        let release = Release::from_json(&text).unwrap();
        assert_eq!(release.version, version("0.1.5"));
        assert_eq!(release.download_url.as_ref(), "https://example.com/pkg");

        let no_asset =
            format!(r#"{{ "version": "0.1.5", "notes_url": "{notes}", "assets": {{}} }}"#);
        assert_eq!(
            Release::from_json(&no_asset).unwrap().download_url.as_ref(),
            notes
        );

        assert_eq!(Release::from_json(r#"{ "version": "five" }"#), None);
    }
}
