//! Dual-layer theme tokens: UI shell semantics + 16-color ANSI palette.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wheelterm_core::WheeltermPaths;

pub const WHEELTERM_DARK_ID: &str = "wheelterm-dark";
pub const WHEELTERM_LIGHT_ID: &str = "wheelterm-light";

/// RGB components in 0.0–1.0 (sRGB-ish linear for GPUI mapping).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rgb01 {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb01 {
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: u32) -> Self {
        let r = ((hex >> 16) & 0xff) as f32 / 255.0;
        let g = ((hex >> 8) & 0xff) as f32 / 255.0;
        let b = (hex & 0xff) as f32 / 255.0;
        Self { r, g, b }
    }

    pub fn relative_luminance(&self) -> f32 {
        fn channel(c: f32) -> f32 {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }
}

pub fn parse_color_string(raw: &str) -> Option<Rgb01> {
    let s = raw.trim().trim_start_matches('#');
    if s.len() != 6 && s.len() != 8 {
        return None;
    }
    let hex = u32::from_str_radix(&s[..6], 16).ok()?;
    Some(Rgb01::from_hex(hex))
}

/// Semantic colors for menus, toolbars, sidebars, status bar, modals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiShellTokens {
    pub background: Rgb01,
    pub foreground: Rgb01,
    pub muted_foreground: Rgb01,
    pub border: Rgb01,
    pub primary: Rgb01,
    pub primary_foreground: Rgb01,
    pub secondary: Rgb01,
    pub secondary_foreground: Rgb01,
    pub popover: Rgb01,
    pub toolbar_button_hover: Rgb01,
    pub toolbar_button_active: Rgb01,
    pub activity_rail: Rgb01,
    pub activity_rail_active: Rgb01,
    pub status_bar: Rgb01,
    pub status_bar_foreground: Rgb01,
    pub split_handle: Rgb01,
    pub accent_indicator: Rgb01,
}

/// Standard 16 ANSI colors for terminal rendering (normal + bright).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnsiPalette {
    pub black: Rgb01,
    pub red: Rgb01,
    pub green: Rgb01,
    pub yellow: Rgb01,
    pub blue: Rgb01,
    pub magenta: Rgb01,
    pub cyan: Rgb01,
    pub white: Rgb01,
    pub bright_black: Rgb01,
    pub bright_red: Rgb01,
    pub bright_green: Rgb01,
    pub bright_yellow: Rgb01,
    pub bright_blue: Rgb01,
    pub bright_magenta: Rgb01,
    pub bright_cyan: Rgb01,
    pub bright_white: Rgb01,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WheelTermTheme {
    pub id: &'static str,
    pub display_name: &'static str,
    pub is_light: bool,
    pub ui: UiShellTokens,
    pub ansi: AnsiPalette,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTheme {
    pub id: String,
    pub display_name: String,
    pub is_light: bool,
    pub ui: UiShellTokens,
    pub ansi: AnsiPalette,
}

impl WheelTermTheme {
    pub fn wheelterm_dark() -> Self {
        WheelTermTheme {
            id: WHEELTERM_DARK_ID,
            display_name: "WheelTerm Dark",
            is_light: false,
            ui: UiShellTokens {
                background: Rgb01::from_hex(0x1e1e1e),
                foreground: Rgb01::from_hex(0xcccccc),
                muted_foreground: Rgb01::from_hex(0x858585),
                border: Rgb01::from_hex(0x3c3c3c),
                primary: Rgb01::from_hex(0x0e639c),
                primary_foreground: Rgb01::from_hex(0xffffff),
                secondary: Rgb01::from_hex(0x252526),
                secondary_foreground: Rgb01::from_hex(0xcccccc),
                popover: Rgb01::from_hex(0x252526),
                toolbar_button_hover: Rgb01::from_hex(0x2a2d2e),
                toolbar_button_active: Rgb01::from_hex(0x094771),
                activity_rail: Rgb01::from_hex(0x333333),
                activity_rail_active: Rgb01::from_hex(0xffffff),
                status_bar: Rgb01::from_hex(0x007acc),
                status_bar_foreground: Rgb01::from_hex(0xffffff),
                split_handle: Rgb01::from_hex(0x3c3c3c),
                accent_indicator: Rgb01::from_hex(0x0e639c),
            },
            ansi: AnsiPalette {
                black: Rgb01::from_hex(0x000000),
                red: Rgb01::from_hex(0xcd3131),
                green: Rgb01::from_hex(0x0dbc79),
                yellow: Rgb01::from_hex(0xe5e510),
                blue: Rgb01::from_hex(0x2472c8),
                magenta: Rgb01::from_hex(0xbc3fbc),
                cyan: Rgb01::from_hex(0x11a8cd),
                white: Rgb01::from_hex(0xe5e5e5),
                bright_black: Rgb01::from_hex(0x666666),
                bright_red: Rgb01::from_hex(0xf14c4c),
                bright_green: Rgb01::from_hex(0x23d18b),
                bright_yellow: Rgb01::from_hex(0xf5f543),
                bright_blue: Rgb01::from_hex(0x3b8eea),
                bright_magenta: Rgb01::from_hex(0xd670d6),
                bright_cyan: Rgb01::from_hex(0x29b8db),
                bright_white: Rgb01::from_hex(0xffffff),
            },
        }
    }

    pub fn wheelterm_light() -> Self {
        WheelTermTheme {
            id: WHEELTERM_LIGHT_ID,
            display_name: "WheelTerm Light",
            is_light: true,
            ui: UiShellTokens {
                background: Rgb01::from_hex(0xffffff),
                foreground: Rgb01::from_hex(0x1e1e1e),
                muted_foreground: Rgb01::from_hex(0x6e6e6e),
                border: Rgb01::from_hex(0xe5e5e5),
                primary: Rgb01::from_hex(0x0066bf),
                primary_foreground: Rgb01::from_hex(0xffffff),
                secondary: Rgb01::from_hex(0xf3f3f3),
                secondary_foreground: Rgb01::from_hex(0x1e1e1e),
                popover: Rgb01::from_hex(0xffffff),
                toolbar_button_hover: Rgb01::from_hex(0xe8e8e8),
                toolbar_button_active: Rgb01::from_hex(0xcce4f7),
                activity_rail: Rgb01::from_hex(0xf3f3f3),
                activity_rail_active: Rgb01::from_hex(0x1e1e1e),
                status_bar: Rgb01::from_hex(0x007acc),
                status_bar_foreground: Rgb01::from_hex(0xffffff),
                split_handle: Rgb01::from_hex(0xe0e0e0),
                accent_indicator: Rgb01::from_hex(0x0066bf),
            },
            ansi: AnsiPalette {
                black: Rgb01::from_hex(0x000000),
                red: Rgb01::from_hex(0xcd3131),
                green: Rgb01::from_hex(0x00a86b),
                yellow: Rgb01::from_hex(0xb58900),
                blue: Rgb01::from_hex(0x0451a5),
                magenta: Rgb01::from_hex(0xbc3fbc),
                cyan: Rgb01::from_hex(0x0598bc),
                white: Rgb01::from_hex(0xe5e5e5),
                bright_black: Rgb01::from_hex(0x666666),
                bright_red: Rgb01::from_hex(0xf14c4c),
                bright_green: Rgb01::from_hex(0x23d18b),
                bright_yellow: Rgb01::from_hex(0xf5f543),
                bright_blue: Rgb01::from_hex(0x3b8eea),
                bright_magenta: Rgb01::from_hex(0xd670d6),
                bright_cyan: Rgb01::from_hex(0x29b8db),
                bright_white: Rgb01::from_hex(0xffffff),
            },
        }
    }

    pub fn to_resolved(&self) -> ResolvedTheme {
        ResolvedTheme {
            id: self.id.to_string(),
            display_name: self.display_name.to_string(),
            is_light: self.is_light,
            ui: self.ui.clone(),
            ansi: self.ansi.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ThemeSelection {
    #[serde(default = "default_theme_id")]
    pub active_id: String,
}

fn default_theme_id() -> String {
    WHEELTERM_DARK_ID.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeCatalogEntry {
    pub id: String,
    pub display_name: String,
    pub builtin: bool,
}

#[derive(Debug, Clone)]
pub struct ThemeLoader {
    pub selection: ThemeSelection,
    catalog: Vec<ThemeCatalogEntry>,
}

impl Default for ThemeLoader {
    fn default() -> Self {
        Self {
            selection: ThemeSelection::default(),
            catalog: builtin_catalog(),
        }
    }
}

impl ThemeLoader {
    pub fn with_selection(active_id: impl Into<String>) -> Self {
        Self {
            selection: ThemeSelection {
                active_id: active_id.into(),
            },
            catalog: builtin_catalog(),
        }
    }

    pub fn refresh_catalog(&mut self, paths: &WheeltermPaths) {
        let mut catalog = builtin_catalog();
        let dir = paths.themes_dir();
        if let Ok(read) = fs::read_dir(&dir) {
            for entry in read.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("json")
                    || path.extension().and_then(|e| e.to_str()) == Some("toml")
                {
                    match read_custom_patch(&path) {
                        Ok(patch) => {
                            let stem = path
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("custom")
                                .to_string();
                            let display_name = patch.name.clone().unwrap_or_else(|| stem.clone());
                            catalog.push(ThemeCatalogEntry {
                                id: stem,
                                display_name,
                                builtin: false,
                            });
                        }
                        Err(err) => {
                            tracing::warn!(
                                path = %path.display(),
                                error = %err,
                                "skipping invalid custom theme file"
                            );
                        }
                    }
                }
            }
        }
        catalog.sort_by(|a, b| {
            b.builtin
                .cmp(&a.builtin)
                .then_with(|| a.display_name.cmp(&b.display_name))
        });
        self.catalog = catalog;
        if !self
            .catalog
            .iter()
            .any(|e| e.id == self.selection.active_id)
        {
            self.selection.active_id = WHEELTERM_DARK_ID.to_string();
        }
    }

    pub fn catalog(&self) -> &[ThemeCatalogEntry] {
        &self.catalog
    }

    pub fn set_active_id(&mut self, id: impl Into<String>) {
        self.selection.active_id = id.into();
    }

    pub fn active_theme(&self, paths: &WheeltermPaths) -> ResolvedTheme {
        let id = self.selection.active_id.as_str();
        match id {
            WHEELTERM_DARK_ID => WheelTermTheme::wheelterm_dark().to_resolved(),
            WHEELTERM_LIGHT_ID => WheelTermTheme::wheelterm_light().to_resolved(),
            custom => {
                let path_json = paths.themes_dir().join(format!("{custom}.json"));
                let path_toml = paths.themes_dir().join(format!("{custom}.toml"));
                let path = if path_json.is_file() {
                    path_json
                } else {
                    path_toml
                };
                match read_custom_patch(&path) {
                    Ok(patch) => resolve_custom_theme(custom, &patch),
                    Err(err) => {
                        tracing::warn!(
                            theme_id = custom,
                            error = %err,
                            "custom theme unavailable; falling back to WheelTerm Dark"
                        );
                        WheelTermTheme::wheelterm_dark().to_resolved()
                    }
                }
            }
        }
    }
}

fn builtin_catalog() -> Vec<ThemeCatalogEntry> {
    vec![
        ThemeCatalogEntry {
            id: WHEELTERM_DARK_ID.to_string(),
            display_name: WheelTermTheme::wheelterm_dark().display_name.to_string(),
            builtin: true,
        },
        ThemeCatalogEntry {
            id: WHEELTERM_LIGHT_ID.to_string(),
            display_name: WheelTermTheme::wheelterm_light().display_name.to_string(),
            builtin: true,
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeBase {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CustomThemePatch {
    pub name: Option<String>,
    #[serde(default)]
    pub base: ThemeBaseName,
    #[serde(default)]
    pub ui: HashMap<String, String>,
    #[serde(default)]
    pub ansi: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeBaseName {
    #[default]
    Dark,
    Light,
}

impl From<ThemeBaseName> for ThemeBase {
    fn from(value: ThemeBaseName) -> Self {
        match value {
            ThemeBaseName::Dark => ThemeBase::Dark,
            ThemeBaseName::Light => ThemeBase::Light,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeParseError {
    Io(String),
    Format(String),
}

impl std::fmt::Display for ThemeParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThemeParseError::Io(msg) => write!(f, "{msg}"),
            ThemeParseError::Format(msg) => write!(f, "{msg}"),
        }
    }
}

fn read_custom_patch(path: &Path) -> Result<CustomThemePatch, ThemeParseError> {
    let bytes = fs::read_to_string(path)
        .map_err(|e| ThemeParseError::Io(format!("read {}: {e}", path.display())))?;
    if path.extension().and_then(|e| e.to_str()) == Some("toml") {
        toml::from_str(&bytes).map_err(|e| ThemeParseError::Format(e.to_string()))
    } else {
        serde_json::from_str(&bytes).map_err(|e| ThemeParseError::Format(e.to_string()))
    }
}

fn resolve_custom_theme(id: &str, patch: &CustomThemePatch) -> ResolvedTheme {
    let base_theme = match ThemeBase::from(patch.base) {
        ThemeBase::Dark => WheelTermTheme::wheelterm_dark(),
        ThemeBase::Light => WheelTermTheme::wheelterm_light(),
    };
    let display_name = patch
        .name
        .clone()
        .unwrap_or_else(|| base_theme.display_name.to_string());
    let ui = apply_ui_patch(&base_theme.ui, &patch.ui);
    let ansi = apply_ansi_patch(&base_theme.ansi, &patch.ansi);
    let is_light = matches!(ThemeBase::from(patch.base), ThemeBase::Light);
    ResolvedTheme {
        id: id.to_string(),
        display_name,
        is_light,
        ui,
        ansi,
    }
}

fn apply_ui_patch(base: &UiShellTokens, patch: &HashMap<String, String>) -> UiShellTokens {
    macro_rules! field {
        ($name:ident) => {
            patch
                .get(stringify!($name))
                .and_then(|s| parse_color_string(s))
                .unwrap_or(base.$name)
        };
    }
    UiShellTokens {
        background: field!(background),
        foreground: field!(foreground),
        muted_foreground: field!(muted_foreground),
        border: field!(border),
        primary: field!(primary),
        primary_foreground: field!(primary_foreground),
        secondary: field!(secondary),
        secondary_foreground: field!(secondary_foreground),
        popover: field!(popover),
        toolbar_button_hover: field!(toolbar_button_hover),
        toolbar_button_active: field!(toolbar_button_active),
        activity_rail: field!(activity_rail),
        activity_rail_active: field!(activity_rail_active),
        status_bar: field!(status_bar),
        status_bar_foreground: field!(status_bar_foreground),
        split_handle: field!(split_handle),
        accent_indicator: field!(accent_indicator),
    }
}

fn apply_ansi_patch(base: &AnsiPalette, patch: &HashMap<String, String>) -> AnsiPalette {
    macro_rules! field {
        ($name:ident) => {
            patch
                .get(stringify!($name))
                .and_then(|s| parse_color_string(s))
                .unwrap_or(base.$name)
        };
    }
    AnsiPalette {
        black: field!(black),
        red: field!(red),
        green: field!(green),
        yellow: field!(yellow),
        blue: field!(blue),
        magenta: field!(magenta),
        cyan: field!(cyan),
        white: field!(white),
        bright_black: field!(bright_black),
        bright_red: field!(bright_red),
        bright_green: field!(bright_green),
        bright_yellow: field!(bright_yellow),
        bright_blue: field!(bright_blue),
        bright_magenta: field!(bright_magenta),
        bright_cyan: field!(bright_cyan),
        bright_white: field!(bright_white),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeImportError {
    InvalidExtension,
    Parse(ThemeParseError),
    Io(String),
    NameCollision,
}

impl std::fmt::Display for ThemeImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThemeImportError::InvalidExtension => {
                write!(f, "theme file must use .json or .toml extension")
            }
            ThemeImportError::Parse(e) => write!(f, "{e}"),
            ThemeImportError::Io(msg) => write!(f, "{msg}"),
            ThemeImportError::NameCollision => {
                write!(f, "a theme with that file name already exists")
            }
        }
    }
}

/// Validate `source` and copy it into `themes_dir`, returning the new theme id (file stem).
pub fn import_theme_file(source: &Path, themes_dir: &Path) -> Result<String, ThemeImportError> {
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .ok_or(ThemeImportError::InvalidExtension)?;
    if ext != "json" && ext != "toml" {
        return Err(ThemeImportError::InvalidExtension);
    }
    let patch = read_custom_patch(source).map_err(ThemeImportError::Parse)?;
    let _resolved = resolve_custom_theme(
        source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("imported"),
        &patch,
    );
    fs::create_dir_all(themes_dir)
        .map_err(|e| ThemeImportError::Io(format!("create themes dir: {e}")))?;
    let file_name = source
        .file_name()
        .ok_or_else(|| ThemeImportError::Io("source has no file name".into()))?;
    let dest = themes_dir.join(file_name);
    if dest.exists() {
        return Err(ThemeImportError::NameCollision);
    }
    fs::copy(source, &dest).map_err(|e| ThemeImportError::Io(format!("copy theme: {e}")))?;
    Ok(dest
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported")
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    /// Use data-dir `themes/` in unit tests (avoids binding to the test executable path on Windows).
    fn test_paths(root: std::path::PathBuf) -> WheeltermPaths {
        WheeltermPaths {
            root,
            windows_readonly_exe_fallback: true,
        }
    }

    #[test]
    fn wheelterm_dark_has_full_ui_and_ansi_sets() {
        let theme = WheelTermTheme::wheelterm_dark();
        assert_eq!(theme.id, WHEELTERM_DARK_ID);
        assert_eq!(theme.ui.background, Rgb01::from_hex(0x1e1e1e));
        assert_eq!(theme.ansi.red, Rgb01::from_hex(0xcd3131));
        assert_eq!(theme.ansi.bright_white, Rgb01::from_hex(0xffffff));
    }

    #[test]
    fn wheelterm_light_is_higher_luminance_than_dark() {
        let dark = WheelTermTheme::wheelterm_dark();
        let light = WheelTermTheme::wheelterm_light();
        assert!(light.ui.background.relative_luminance() > dark.ui.background.relative_luminance());
        assert!(light.ui.foreground.relative_luminance() < dark.ui.foreground.relative_luminance());
        assert!(light.is_light);
        assert!(!dark.is_light);
    }

    #[test]
    fn theme_loader_defaults_to_wheelterm_dark() {
        let dir = tempdir().unwrap();
        let paths = test_paths(dir.path().to_path_buf());
        let loader = ThemeLoader::default();
        assert_eq!(loader.active_theme(&paths).display_name, "WheelTerm Dark");
    }

    #[test]
    fn custom_json_partial_ui_falls_back_to_dark_base() {
        let dir = tempdir().unwrap();
        let paths = test_paths(dir.path().to_path_buf());
        let themes = paths.themes_dir();
        fs::create_dir_all(&themes).unwrap();
        fs::write(
            themes.join("accent-only.json"),
            r##"{"name":"Accent Tweaks","base":"dark","ui":{"primary":"#ff00ff"}}"##,
        )
        .unwrap();
        let mut loader = ThemeLoader::with_selection("accent-only");
        loader.refresh_catalog(&paths);
        let resolved = loader.active_theme(&paths);
        assert_eq!(resolved.ui.primary, Rgb01::from_hex(0xff00ff));
        assert_eq!(
            resolved.ui.background,
            WheelTermTheme::wheelterm_dark().ui.background
        );
    }

    #[test]
    fn custom_toml_uses_light_base() {
        let dir = tempdir().unwrap();
        let paths = test_paths(dir.path().to_path_buf());
        let themes = paths.themes_dir();
        fs::create_dir_all(&themes).unwrap();
        fs::write(
            themes.join("soft.toml"),
            "name = \"Soft Light\"\nbase = \"light\"\n[ui]\nbackground = \"#fafafa\"\n",
        )
        .unwrap();
        let loader = ThemeLoader::with_selection("soft");
        let resolved = loader.active_theme(&paths);
        assert_eq!(resolved.ui.background, Rgb01::from_hex(0xfafafa));
        assert_eq!(
            resolved.ui.foreground,
            WheelTermTheme::wheelterm_light().ui.foreground
        );
    }

    #[test]
    fn invalid_custom_file_skipped_in_catalog_scan() {
        let dir = tempdir().unwrap();
        let paths = test_paths(dir.path().to_path_buf());
        let themes = paths.themes_dir();
        fs::create_dir_all(&themes).unwrap();
        fs::write(themes.join("broken.json"), "{not json").unwrap();
        let mut loader = ThemeLoader::default();
        loader.refresh_catalog(&paths);
        assert!(!loader.catalog().iter().any(|e| e.id == "broken"));
    }

    #[test]
    fn import_theme_round_trip() {
        let dir = tempdir().unwrap();
        let paths = test_paths(dir.path().to_path_buf());
        let themes = paths.themes_dir();
        let src = dir.path().join("my-theme.json");
        fs::write(&src, r##"{"base":"dark","ui":{"border":"#123456"}}"##).unwrap();
        let id = import_theme_file(&src, &themes).unwrap();
        assert_eq!(id, "my-theme");
        let loader = ThemeLoader::with_selection(&id);
        assert_eq!(
            loader.active_theme(&paths).ui.border,
            Rgb01::from_hex(0x123456)
        );
    }

    #[test]
    fn parse_color_accepts_hash_hex() {
        assert_eq!(
            parse_color_string("#0e639c").unwrap(),
            Rgb01::from_hex(0x0e639c)
        );
    }
}
