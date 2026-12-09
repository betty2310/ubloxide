//! The choices of the user that last from one run to the next: the theme
//! and the font. They are in `settings.json` in the config folder of the
//! system, such as `~/Library/Application Support/ubloxide` on macOS.

use std::path::PathBuf;

use gpui_kit::Global;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Light or dark as the system is.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontChoice {
    /// JetBrains Mono for all text. It comes with the app.
    #[default]
    JetBrainsMono,
    /// The font of the system for text, and its fixed-width font for data.
    System,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub font: FontChoice,
}

impl Global for Settings {}

impl ThemeChoice {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Same as the system",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

impl FontChoice {
    pub const ALL: [Self; 2] = [Self::JetBrainsMono, Self::System];

    pub fn label(self) -> &'static str {
        match self {
            Self::JetBrainsMono => "JetBrains Mono",
            Self::System => "System font",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::JetBrainsMono => "jetbrains-mono",
            Self::System => "system",
        }
    }
}

impl Settings {
    /// The saved settings, or the defaults when there is no file or it is
    /// not valid.
    pub fn load() -> Self {
        path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| Self::from_json(&text))
            .unwrap_or_default()
    }

    /// Writes the settings. A failure only loses the choice for the next
    /// run, so the caller can ignore it.
    pub fn save(&self) -> std::io::Result<()> {
        let path = path().ok_or(std::io::ErrorKind::NotFound)?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, self.to_json())
    }

    /// Reads what it knows and keeps the default for each value that is
    /// missing or unknown, so that an old or a hand-edited file still works.
    fn from_json(text: &str) -> Self {
        let value: Value = serde_json::from_str(text).unwrap_or_default();
        let text_of = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default();
        Self {
            theme: ThemeChoice::ALL
                .into_iter()
                .find(|choice| choice.key() == text_of("theme"))
                .unwrap_or_default(),
            font: FontChoice::ALL
                .into_iter()
                .find(|choice| choice.key() == text_of("font"))
                .unwrap_or_default(),
        }
    }

    fn to_json(self) -> String {
        let value = json!({ "theme": self.theme.key(), "font": self.font.key() });
        format!("{value:#}\n")
    }
}

fn path() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let folder = if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else if cfg!(target_os = "windows") {
        var("APPDATA")?
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
    };
    Some(folder.join("ubloxide").join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::{FontChoice, Settings, ThemeChoice};

    #[test]
    fn reads_what_it_wrote_and_keeps_defaults_for_unknown_values() {
        let chosen = Settings {
            theme: ThemeChoice::Light,
            font: FontChoice::System,
        };
        assert_eq!(Settings::from_json(&chosen.to_json()), chosen);

        let partly = Settings::from_json(r#"{ "theme": "dark", "font": "Comic Sans" }"#);
        assert_eq!(partly.theme, ThemeChoice::Dark);
        assert_eq!(partly.font, FontChoice::JetBrainsMono);
        assert_eq!(Settings::from_json("not json"), Settings::default());
    }
}
