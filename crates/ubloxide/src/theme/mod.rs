//! The look of the app: Zed's One Dark and One Light colors, the bundled
//! JetBrains Mono font, and the colors that only this app needs, such as one
//! color for each GNSS constellation.
//!
//! The colors of gpui-component's theme are in `themes.json`, so buttons,
//! tabs, menus, lists, and tables follow the theme by themselves. Read them
//! with `cx.theme()`. Read the app colors with [`palette`]. `docs/THEME.md`
//! says which color to use for what.

use std::borrow::Cow;
use std::rc::Rc;

use gnss_core::msg::Gnss;
use gpui_kit::component::{ActiveTheme as _, Icon, Theme, ThemeConfig, ThemeMode, ThemeSet};
use gpui_kit::*;

use crate::settings::{FontChoice, Settings, ThemeChoice};

/// The family name inside the bundled font files. The files have no
/// ligatures, so `->` and `!=` in data stay as typed.
pub const JETBRAINS_MONO: &str = "JetBrains Mono NL";

/// JetBrains Mono NL 2.304, including italic faces for the headings.
const FONTS: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-Light.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-LightItalic.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-Regular.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-Italic.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-Medium.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-MediumItalic.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-SemiBoldItalic.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-Bold.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMonoNL-BoldItalic.ttf"),
];

/// Lucide icons that the default icon set of gpui-kit does not have. The
/// app draws them from these bytes, so it does not need the whole set of
/// 1,800 icons. Draw one with [`icon`]; it takes the color of the text.
pub mod icons {
    pub const GLOBE: &[u8] = include_bytes!("../../assets/icons/globe.svg");
    pub const FIX: &[u8] = include_bytes!("../../assets/icons/locate-fixed.svg");
    pub const NO_FIX: &[u8] = include_bytes!("../../assets/icons/locate-off.svg");
    pub const JAMMING: &[u8] = include_bytes!("../../assets/icons/zap.svg");
    pub const SPOOFING: &[u8] = include_bytes!("../../assets/icons/shield-alert.svg");
    pub const PROBLEM: &[u8] = include_bytes!("../../assets/icons/triangle-alert.svg");
    pub const RESET: &[u8] = include_bytes!("../../assets/icons/rotate-ccw.svg");
    pub const GRIP: &[u8] = include_bytes!("../../assets/icons/grip-vertical.svg");
}

pub fn icon(svg: &[u8]) -> Icon {
    Icon::default().data(svg)
}

/// The colors that gpui-component's theme has no place for.
// The panel slices read the constellation colors as they land.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Palette {
    pub gps: Hsla,
    pub galileo: Hsla,
    pub glonass: Hsla,
    pub beidou: Hsla,
    pub qzss: Hsla,
    pub sbas: Hsla,
    pub navic: Hsla,
    /// A constellation that the app does not know.
    pub other_gnss: Hsla,
    /// The colors of the lines in a chart, in this order.
    pub series: [Hsla; 5],
    /// The Rust orange of the app icon. Only for small brand marks, never
    /// for state: orange is not a warning.
    pub brand: Hsla,
}

impl Global for Palette {}

#[allow(dead_code)]
impl Palette {
    pub fn gnss(&self, gnss: Gnss) -> Hsla {
        match gnss {
            Gnss::Gps => self.gps,
            Gnss::Galileo => self.galileo,
            Gnss::Glonass => self.glonass,
            Gnss::BeiDou => self.beidou,
            Gnss::Qzss => self.qzss,
            Gnss::Sbas => self.sbas,
            Gnss::NavIc => self.navic,
            Gnss::Other(_) => self.other_gnss,
        }
    }

    /// The syntax colors of One Dark, so that the data looks like Zed.
    fn dark() -> Self {
        Self {
            gps: rgb(0x74ade8).into(),
            galileo: rgb(0xb477cf).into(),
            glonass: rgb(0xbf956a).into(),
            beidou: rgb(0x6eb4bf).into(),
            qzss: rgb(0xa1c181).into(),
            sbas: rgb(0xa9afbc).into(),
            navic: rgb(0xdfc184).into(),
            other_gnss: rgb(0x788ca6).into(),
            series: [0x74ade8, 0xdfc184, 0xb477cf, 0x6eb4bf, 0xd07277].map(|c| rgb(c).into()),
            brand: rgb(0xf26a21).into(),
        }
    }

    /// The syntax colors of One Light.
    fn light() -> Self {
        Self {
            gps: rgb(0x5c78e2).into(),
            galileo: rgb(0xa449ab).into(),
            glonass: rgb(0xad6e25).into(),
            beidou: rgb(0x3882b7).into(),
            qzss: rgb(0x669f59).into(),
            sbas: rgb(0x58585a).into(),
            navic: rgb(0xc18401).into(),
            other_gnss: rgb(0x7274a7).into(),
            series: [0x5c78e2, 0xc18401, 0xa449ab, 0x3882b7, 0xd36151].map(|c| rgb(c).into()),
            brand: rgb(0xe2561b).into(),
        }
    }
}

/// The app colors of the theme on screen.
pub fn palette(cx: &App) -> &Palette {
    cx.global::<Palette>()
}

/// Loads the fonts and the two themes, and shows the theme of the settings.
/// Call it once, after `gpui_kit::init`.
pub fn init(settings: Settings, cx: &mut App) {
    let fonts = FONTS.iter().map(|bytes| Cow::Borrowed(*bytes)).collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("Cannot load the JetBrains Mono font: {error}");
    }
    let set: ThemeSet = serde_json::from_str(include_str!("themes.json"))
        .expect("themes.json is a valid gpui-component theme set");
    let config = |mode: ThemeMode| -> Rc<ThemeConfig> {
        let found = set.themes.iter().find(|theme| theme.mode == mode);
        Rc::new(
            found
                .expect("themes.json has a light and a dark theme")
                .clone(),
        )
    };
    let (light, dark) = (config(ThemeMode::Light), config(ThemeMode::Dark));
    Theme::update(cx, |theme| {
        theme.light_theme = light;
        theme.dark_theme = dark;
    });
    cx.set_global(settings);
    apply(None, cx);
}

/// Shows the theme and the font of the [`Settings`] global. Call it again
/// when the settings or the light or dark mode of the system change.
pub fn apply(window: Option<&mut Window>, cx: &mut App) {
    let settings = cx.global::<Settings>().clone();
    let mode = match settings.theme {
        ThemeChoice::Light => ThemeMode::Light,
        ThemeChoice::Dark => ThemeMode::Dark,
        ThemeChoice::System => match &window {
            Some(window) => window.appearance().into(),
            None => cx.window_appearance().into(),
        },
    };
    Theme::change(mode, window, cx);
    let (text, data): (SharedString, SharedString) = match settings.font {
        FontChoice::System => (".SystemUIFont".into(), system_mono_font().into()),
        FontChoice::Family(family) if installed_fonts(cx).contains(&family) => {
            (family.clone(), family)
        }
        // A saved family can disappear between runs. Keep the preference on disk.
        _ => (JETBRAINS_MONO.into(), JETBRAINS_MONO.into()),
    };
    let data = if data == JETBRAINS_MONO || is_fixed_width(&body_font(data.clone(), cx), cx) {
        data
    } else {
        JETBRAINS_MONO.into()
    };
    Theme::update(cx, |theme| {
        theme.font_family = text;
        theme.mono_font_family = data;
    });
    cx.set_global(if mode.is_dark() {
        Palette::dark()
    } else {
        Palette::light()
    });
}

/// The installed font families that Settings offers after JetBrains
/// Mono and the system font, by name. It leaves out the bundled font and the
/// hidden families: macOS names its own UI fonts with a dot, and Windows
/// names its vertical fonts with an at sign.
pub fn installed_fonts(cx: &App) -> Vec<SharedString> {
    cx.text_system()
        .all_font_names()
        .into_iter()
        .filter(|name| name != JETBRAINS_MONO && !name.starts_with(['.', '@']))
        .map(SharedString::from)
        .collect()
}

pub fn body_font(family: SharedString, cx: &App) -> Font {
    let settings = cx.global::<Settings>();
    Font {
        weight: body_weight(settings.font_weight, &family, cfg!(windows)),
        style: settings.font_style,
        ..font(family)
    }
}

// DirectWrite used to get Medium by omitting Regular from the bundle.
// Keep that default for JetBrains Mono only, including its use for data.
fn body_weight(choice: Option<FontWeight>, family: &str, windows: bool) -> FontWeight {
    choice.unwrap_or(if windows && family == JETBRAINS_MONO {
        FontWeight::MEDIUM
    } else {
        FontWeight::NORMAL
    })
}

pub fn data_font(cx: &App) -> Font {
    body_font(cx.theme().mono_font_family.clone(), cx)
}

fn is_fixed_width(face: &Font, cx: &App) -> bool {
    let text = cx.text_system();
    // GPUI selects the closest available face. Measure that face, not Regular.
    let id = text.resolve_font(face);
    let width = |ch| text.advance(id, px(16.), ch).ok().map(|size| size.width);
    let Some(cell) = width('0') else { return false };
    cell > px(0.) && "iW123456789".chars().all(|ch| width(ch) == Some(cell))
}

fn system_mono_font() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(target_os = "windows") {
        "Consolas"
    } else {
        "DejaVu Sans Mono"
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::FontWeight;

    use super::{JETBRAINS_MONO, body_weight};

    #[test]
    fn only_the_bundled_font_defaults_to_medium_on_windows() {
        assert_eq!(body_weight(None, JETBRAINS_MONO, true), FontWeight::MEDIUM);
        assert_eq!(body_weight(None, JETBRAINS_MONO, false), FontWeight::NORMAL);
        assert_eq!(body_weight(None, "Consolas", true), FontWeight::NORMAL);
        for weight in [FontWeight::LIGHT, FontWeight::NORMAL, FontWeight::MEDIUM] {
            assert_eq!(body_weight(Some(weight), JETBRAINS_MONO, true), weight);
        }
    }
}
