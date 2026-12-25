//! Desktop-only preferences. Import the old flat settings before the engine
//! can save its narrower settings schema for the first time.
use anyhow::{Context, Result};
use boxpilot_core::store::{Paths, write_atomic};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// UI language. `System` follows the Windows display language.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Language {
    #[default]
    System,
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-CN")]
    SimplifiedChinese,
    #[serde(rename = "zh-TW")]
    TraditionalChinese,
    #[serde(rename = "ru")]
    Russian,
}

impl Language {
    pub const ALL: [Language; 5] = [
        Language::System,
        Language::English,
        Language::SimplifiedChinese,
        Language::TraditionalChinese,
        Language::Russian,
    ];

    /// The language's own name.
    pub fn native_name(&self) -> &'static str {
        match self {
            Language::System => "System",
            Language::English => "English",
            Language::SimplifiedChinese => "简体中文",
            Language::TraditionalChinese => "繁體中文",
            Language::Russian => "Русский",
        }
    }

    /// Maps a BCP-47 locale such as `zh-TW` or `ru-RU` to a supported language.
    pub fn from_locale(locale: &str) -> Language {
        let l = locale.to_ascii_lowercase().replace('_', "-");
        if l.starts_with("zh") {
            if l.contains("hant") || l.ends_with("-tw") || l.ends_with("-hk") || l.ends_with("-mo")
            {
                Language::TraditionalChinese
            } else {
                Language::SimplifiedChinese
            }
        } else if l.starts_with("ru") {
            Language::Russian
        } else {
            Language::English
        }
    }
}

/// Which graphics processor renders the UI. Applied at start-up.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum GpuPreference {
    /// The operating system's choice.
    #[default]
    Auto,
    /// The integrated GPU, to save battery.
    PowerSaving,
    /// The discrete GPU.
    HighPerformance,
    /// No GPU: render on the CPU (Linux / Mesa only).
    Software,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    #[default]
    System,
    Light,
    Dark,
}

/// Theme colour for buttons, switches, selections and focus.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    /// The accent chosen in the OS (Blue when it can't be read).
    #[default]
    System,
    Blue,
    Teal,
    Green,
    Violet,
    Pink,
    Orange,
    /// Black and white.
    Graphite,
}

impl Accent {
    pub const ALL: [Accent; 8] = [
        Self::System,
        Self::Blue,
        Self::Teal,
        Self::Green,
        Self::Violet,
        Self::Pink,
        Self::Orange,
        Self::Graphite,
    ];
}

/// Window material behind translucent surfaces (Windows 11).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    /// Tinted by the desktop wallpaper.
    Mica,
    /// Mica with a stronger wallpaper tint (the default: more colour shows).
    #[default]
    MicaAlt,
    /// Blurs whatever is behind the window.
    Acrylic,
    /// macOS-style smooth frosted glass (Windows 11 only).
    Frosted,
}

impl Backdrop {
    pub const ALL: [Backdrop; 4] = [Self::Mica, Self::MicaAlt, Self::Acrylic, Self::Frosted];
}

/// Primary UI typeface preference (applied live without restart).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiFont {
    /// Follow the operating system's native UI typeface (Segoe UI Variable / SF Pro / system sans).
    #[default]
    #[serde(alias = "google_sans")]
    System,
    /// Source Han Sans / Noto Sans SC (思源黑体) for unified CJK + Latin typography.
    SourceHanSans,
}

impl UiFont {
    pub const ALL: [UiFont; 2] = [Self::System, Self::SourceHanSans];
}

/// What to do when a newer BoxPilot is published.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum UpdateMode {
    /// Download and install in the background; it runs from the next start.
    Auto,
    /// Only tell the user.
    #[default]
    Notify,
    /// Never check.
    Off,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct SavedWindow {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct DesktopSettings {
    /// Connections page: column widths the user dragged to (empty: defaults).
    pub conn_columns: Vec<f32>,
    pub language: Language,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    /// Closing to the tray destroys the window to free UI memory; the proxy keeps running.
    pub lightweight: bool,
    pub theme: ThemePref,
    pub accent: Accent,
    /// Windows 11 Mica backdrop behind the sidebar.
    pub mica: bool,
    pub backdrop: Backdrop,
    /// How much of the backdrop shows through pages and cards, in percent.
    pub transparency: u32,
    /// Primary UI typeface (System / Source Han Sans).
    pub ui_font: UiFont,
    pub gpu: GpuPreference,
    pub update_mode: UpdateMode,
    /// Unix time of the last update check.
    pub last_update_check: i64,
    /// Interface size in percent; 0 follows the OS text-size setting.
    pub ui_scale: u32,
    pub reduce_motion: bool,
    /// Dashboard: the last minute of traffic under the current speeds.
    pub traffic_chart: bool,
    /// Window position and size from the last session (logical pixels).
    pub window: Option<SavedWindow>,
}
impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            conn_columns: Vec::new(),
            language: Language::System,
            start_minimized: false,
            close_to_tray: true,
            lightweight: true,
            theme: ThemePref::System,
            accent: Accent::System,
            mica: true,
            backdrop: Backdrop::MicaAlt,
            transparency: 40,
            ui_font: UiFont::System,
            gpu: GpuPreference::Auto,
            update_mode: UpdateMode::Notify,
            last_update_check: 0,
            ui_scale: 0,
            reduce_motion: false,
            traffic_chart: true,
            window: None,
        }
    }
}

pub struct Preferences {
    pub current: DesktopSettings,
    path: PathBuf,
    pub error: Option<String>,
    import_legacy: bool,
    frozen: bool,
}

impl Preferences {
    pub fn load(paths: &Paths) -> Self {
        let path = paths.root.join("desktop.json");
        let mut import_legacy = false;
        let mut read = || -> Result<DesktopSettings> {
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    match std::fs::read(paths.settings_file()) {
                        Ok(bytes) => {
                            import_legacy = true;
                            bytes
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                            return Ok(DesktopSettings::default());
                        }
                        Err(e) => return Err(e.into()),
                    }
                }
                Err(e) => return Err(e.into()),
            };
            // Do not echo serde diagnostics from a file that may contain credentials.
            serde_json::from_slice(&bytes).map_err(|e| {
                anyhow::anyhow!(
                    "invalid settings at line {}, column {}",
                    e.line(),
                    e.column()
                )
            })
        };
        let (current, error) = match read() {
            Ok(value) => (value, None),
            Err(e) => {
                let source = if import_legacy {
                    paths.settings_file()
                } else {
                    path.clone()
                };
                (
                    DesktopSettings::default(),
                    Some(format!("{}: {e}", source.display())),
                )
            }
        };
        Self {
            current,
            path,
            error,
            import_legacy,
            frozen: false,
        }
    }

    /// Only the primary instance is allowed to commit migration.
    pub fn migrate(&self) -> Result<()> {
        if self.import_legacy && self.error.is_none() {
            // A concurrent first launch may already have migrated and edited the file.
            // Never replace its preferences with an older snapshot.
            use std::io::Write as _;
            let dir = self
                .path
                .parent()
                .context("desktop preferences directory")?;
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            file.write_all(&serde_json::to_vec_pretty(&self.current)?)?;
            file.persist_noclobber(&self.path)?;
        }
        Ok(())
    }

    pub fn edit(&mut self, edit: impl FnOnce(&mut DesktopSettings)) -> Result<bool> {
        if self.frozen {
            return Ok(false);
        }
        if let Some(reason) = &self.error {
            anyhow::bail!("{reason}")
        }
        let mut next = self.current.clone();
        edit(&mut next);
        if next == self.current {
            return Ok(false);
        }
        write_atomic(&self.path, &serde_json::to_vec_pretty(&next)?)?;
        self.current = next;
        Ok(true)
    }

    pub fn reset(&mut self) -> Result<()> {
        self.frozen = true;
        match std::fs::remove_file(&self.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).context("reset desktop preferences")
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_is_independent_and_preserves_old_settings() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path().to_owned());
        let legacy = br#"{"mixed_port":8888,"clash_api_secret":"private","ui_scale":125,"reduce_motion":true,"conn_columns":[14.0],"update_mode":"off"}"#;
        std::fs::write(paths.settings_file(), legacy).unwrap();
        let mut prefs = Preferences::load(&paths);
        prefs.migrate().unwrap();
        assert!(prefs.current.reduce_motion);
        assert_eq!(prefs.current.update_mode, UpdateMode::Off);
        assert_eq!(prefs.current.conn_columns, vec![14.0]);
        assert!(
            !std::fs::read_to_string(&prefs.path)
                .unwrap()
                .contains("private")
        );
        prefs.edit(|s| s.ui_scale = 150).unwrap();
        assert_eq!(Preferences::load(&paths).current.ui_scale, 150);
        assert_eq!(std::fs::read(paths.settings_file()).unwrap(), legacy);
        let core: boxpilot_core::model::EngineSettings = serde_json::from_slice(legacy).unwrap();
        assert_eq!(core.mixed_port, 8888);
        assert!(
            serde_json::to_value(core)
                .unwrap()
                .get("ui_scale")
                .is_none()
        );
        prefs.reset().unwrap();
        assert!(!prefs.edit(|s| s.ui_scale = 175).unwrap());
        assert!(!prefs.path.exists());
    }
    #[test]
    fn traffic_chart_defaults_on_for_existing_files_and_stays_off_once_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path().to_owned());
        std::fs::write(paths.root.join("desktop.json"), br#"{"ui_scale":115}"#).unwrap();
        let mut prefs = Preferences::load(&paths);
        assert!(prefs.current.traffic_chart);
        prefs.edit(|s| s.traffic_chart = false).unwrap();
        let reopened = Preferences::load(&paths).current;
        assert!(!reopened.traffic_chart);
        assert_eq!(reopened.ui_scale, 115);
        // Hiding the chart is a desktop choice and never reaches the engine file.
        assert!(!paths.settings_file().exists());
    }
    #[test]
    fn unreadable_preferences_are_never_overwritten_on_close() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path().to_owned());
        let file = paths.root.join("desktop.json");
        std::fs::write(&file, b"broken").unwrap();
        let mut prefs = Preferences::load(&paths);
        assert!(prefs.edit(|s| s.reduce_motion = true).is_err());
        assert_eq!(std::fs::read(file).unwrap(), b"broken");
    }
}
