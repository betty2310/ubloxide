//! The choices of the user that last from one run to the next: the theme,
//! the font, the layout of the panes, and the update choices. They are in
//! `settings.json` in the config folder of the system, such as
//! `~/Library/Application Support/ubloxide` on macOS.

use std::path::PathBuf;

use gpui_kit::{Global, SharedString};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Light or dark as the system is.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FontChoice {
    /// JetBrains Mono for all text. It comes with the app.
    #[default]
    JetBrainsMono,
    /// The font of the system for text, and its fixed-width font for data.
    System,
    /// An installed font family for text. Data uses it too when it is
    /// fixed-width, and JetBrains Mono when it is not.
    Family(SharedString),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    /// The choices that the menu shows by name. The other fonts are in a
    /// submenu.
    pub const NAMED: [Self; 2] = [Self::JetBrainsMono, Self::System];

    pub fn label(&self) -> &str {
        match self {
            Self::JetBrainsMono => "JetBrains Mono",
            Self::System => "System font",
            Self::Family(family) => family,
        }
    }

    /// The text in the file. A family is saved by its name.
    fn key(&self) -> &str {
        match self {
            Self::JetBrainsMono => "jetbrains-mono",
            Self::System => "system",
            Self::Family(family) => family,
        }
    }

    fn from_key(key: &str) -> Self {
        Self::NAMED
            .into_iter()
            .find(|choice| choice.key() == key)
            .unwrap_or_else(|| match key {
                "" => Self::default(),
                family => Self::Family(SharedString::new(family)),
            })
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
        write(self.to_value())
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
            font: FontChoice::from_key(text_of("font")),
        }
    }

    fn to_value(&self) -> Value {
        json!({ "theme": self.theme.key(), "font": self.font.key() })
    }
}

/// The saved layout of the panes, as `app/layout.rs` wrote it.
pub fn load_layout() -> Option<Value> {
    read().get("layout").cloned()
}

/// Saves the layout of the panes. A failure only loses the layout for the
/// next run, so the caller can ignore it.
pub fn save_layout(layout: Value) -> std::io::Result<()> {
    write(json!({ "layout": layout }))
}

/// The update choices, as `app/update.rs` wrote them.
pub fn load_updates() -> Option<Value> {
    read().get("updates").cloned()
}

/// Saves the update choices. A failure only loses them for the next run, so
/// the caller can ignore it.
pub fn save_updates(updates: Value) -> std::io::Result<()> {
    write(json!({ "updates": updates }))
}

/// The file as an object; an empty one when there is no file or it is not
/// valid.
fn read() -> Value {
    path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// Writes the keys of `values` and keeps the other keys of the file, so the
/// theme and the layout do not overwrite each other.
fn write(values: Value) -> std::io::Result<()> {
    let path = path().ok_or(std::io::ErrorKind::NotFound)?;
    let mut file = read();
    if let (Some(file), Value::Object(values)) = (file.as_object_mut(), values) {
        file.extend(values);
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, format!("{file:#}\n"))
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
        assert_eq!(Settings::from_json(&chosen.to_value().to_string()), chosen);

        let family = Settings {
            theme: ThemeChoice::Dark,
            font: FontChoice::Family("Comic Sans MS".into()),
        };
        assert_eq!(Settings::from_json(&family.to_value().to_string()), family);

        let partly = Settings::from_json(r#"{ "theme": "sepia", "font": 12 }"#);
        assert_eq!(partly.theme, ThemeChoice::System);
        assert_eq!(partly.font, FontChoice::JetBrainsMono);
        assert_eq!(Settings::from_json("not json"), Settings::default());
    }
}
