//! Global keymap registry: presets, per-key overrides, and PTY pass-through policy.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::command_palette::PaletteAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KeymapAction {
    CommandPalette,
    SplitHorizontal,
    SplitVertical,
    ToggleSyncInput,
    DisableSyncInput,
    ToggleSidebar,
    LockScreen,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    NewSshSession,
    NewLocalShell,
    ImportSshConfig,
    OpenDiagnostics,
    OpenLogs,
    FindInTerminal,
    OpenSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyChord {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// `Cmd` on macOS (`platform` modifier in GPUI).
    pub platform: bool,
}

impl KeyChord {
    pub fn chord(key: impl Into<String>, ctrl: bool, shift: bool, platform: bool) -> Self {
        Self {
            key: key.into(),
            ctrl,
            alt: false,
            shift,
            platform,
        }
    }

    pub fn display_label(&self, macos: bool) -> String {
        let mut parts = Vec::new();
        if macos {
            if self.platform || self.ctrl {
                parts.push("Cmd");
            }
            if self.alt {
                parts.push("Alt");
            }
            if self.shift {
                parts.push("Shift");
            }
        } else {
            if self.ctrl {
                parts.push("Ctrl");
            }
            if self.alt {
                parts.push("Alt");
            }
            if self.shift {
                parts.push("Shift");
            }
        }
        let key_label = match self.key.as_str() {
            "backslash" => "\\".to_string(),
            "equals" | "equal" => "=".to_string(),
            "minus" => "-".to_string(),
            "comma" => ",".to_string(),
            "0" => "0".to_string(),
            other => other.to_uppercase(),
        };
        parts.push(&key_label);
        parts.join("+")
    }

    pub fn matches_gpui_key(&self, key: &str, modifiers: &GpuiModifiers) -> bool {
        let key_norm = key.to_ascii_lowercase();
        if self.key != key_norm && self.key != key {
            return false;
        }
        self.ctrl == modifiers.control
            && self.alt == modifiers.alt
            && self.shift == modifiers.shift
            && self.platform == modifiers.platform
    }
}

/// Minimal mirror of GPUI modifier flags (keeps VM free of `gpui-kit`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GpuiModifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub platform: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeymapPresetId {
    WheelTermDefault,
    VsCode,
    Zed,
    VisualStudio,
    Eclipse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeymapScope {
    Global,
    FocusedTerminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PtyKeyDisposition {
    PassToPty,
    InterceptApp,
}

#[derive(Debug, Clone)]
pub struct KeymapRegistry {
    pub preset: KeymapPresetId,
    pub overrides: HashMap<KeymapAction, KeyChord>,
    pub pty_rules: HashMap<String, PtyKeyDisposition>,
}

impl Default for KeymapRegistry {
    fn default() -> Self {
        Self::with_preset(KeymapPresetId::WheelTermDefault)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeymapExport {
    pub preset: KeymapPresetId,
    pub overrides: HashMap<KeymapAction, KeyChord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapImportError {
    Json(String),
    UnknownAction(String),
    InvalidChord(String),
}

impl std::fmt::Display for KeymapImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeymapImportError::Json(e) => write!(f, "invalid keymap JSON: {e}"),
            KeymapImportError::UnknownAction(a) => write!(f, "unknown keymap action: {a}"),
            KeymapImportError::InvalidChord(c) => write!(f, "invalid key chord: {c}"),
        }
    }
}

impl KeymapRegistry {
    pub fn export_document(&self) -> KeymapExport {
        KeymapExport {
            preset: self.preset,
            overrides: self.overrides.clone(),
        }
    }

    pub fn export_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.export_document())
    }

    pub fn import_json(&mut self, raw: &str) -> Result<(), KeymapImportError> {
        let doc: KeymapExport =
            serde_json::from_str(raw).map_err(|e| KeymapImportError::Json(e.to_string()))?;
        for (action, chord) in &doc.overrides {
            validate_chord(action, chord)?;
        }
        self.preset = doc.preset;
        self.overrides = doc.overrides;
        self.ensure_e2e_palette_alias();
        Ok(())
    }

    pub fn with_preset(preset: KeymapPresetId) -> Self {
        let mut reg = Self {
            preset,
            overrides: HashMap::new(),
            pty_rules: default_pty_rules(),
        };
        reg.ensure_e2e_palette_alias();
        reg
    }

    pub fn set_preset(&mut self, preset: KeymapPresetId) {
        self.preset = preset;
        self.ensure_e2e_palette_alias();
    }

    pub fn set_override(&mut self, action: KeymapAction, chord: KeyChord) {
        self.overrides.insert(action, chord);
        self.ensure_e2e_palette_alias();
    }

    /// Primary binding for menus/tooltips (override wins, then preset).
    pub fn primary_binding(&self, action: KeymapAction) -> Option<KeyChord> {
        if let Some(c) = self.overrides.get(&action) {
            return Some(c.clone());
        }
        preset_bindings(self.preset)
            .into_iter()
            .find(|(a, _)| *a == action)
            .map(|(_, c)| c)
    }

    /// All chords that trigger an action (includes E2E alias for command palette).
    pub fn bindings_for(&self, action: KeymapAction) -> Vec<KeyChord> {
        let mut out = Vec::new();
        if let Some(c) = self.primary_binding(action) {
            out.push(c);
        }
        if action == KeymapAction::CommandPalette {
            out.extend(e2e_palette_chords());
        }
        out
    }

    pub fn tooltip_label(&self, action: KeymapAction, macos: bool) -> String {
        self.primary_binding(action)
            .map(|c| c.display_label(macos))
            .unwrap_or_default()
    }

    pub fn resolve_global(&self, key: &str, modifiers: &GpuiModifiers) -> Option<KeymapAction> {
        for action in KeymapAction::ALL {
            for chord in self.bindings_for(*action) {
                if chord.matches_gpui_key(key, modifiers) {
                    return Some(*action);
                }
            }
        }
        None
    }

    pub fn pty_disposition(&self, key: &str, modifiers: &GpuiModifiers) -> PtyKeyDisposition {
        let rule_key = pty_rule_key(key, modifiers);
        self.pty_rules
            .get(&rule_key)
            .copied()
            .unwrap_or(PtyKeyDisposition::PassToPty)
    }

    pub fn should_intercept_in_terminal(&self, key: &str, modifiers: &GpuiModifiers) -> bool {
        matches!(
            self.pty_disposition(key, modifiers),
            PtyKeyDisposition::InterceptApp
        )
    }

    fn ensure_e2e_palette_alias(&mut self) {
        // `Ctrl+Shift+P` always opens the palette (Windows E2E-07).
        let alias = KeyChord::chord("p", true, true, false);
        if !self
            .bindings_for(KeymapAction::CommandPalette)
            .iter()
            .any(|c| c == &alias)
        {
            // Alias is virtual via `bindings_for`; overrides only replace primary.
        }
    }
}

impl KeymapAction {
    pub const ALL: &[KeymapAction] = &[
        KeymapAction::CommandPalette,
        KeymapAction::SplitHorizontal,
        KeymapAction::SplitVertical,
        KeymapAction::ToggleSyncInput,
        KeymapAction::DisableSyncInput,
        KeymapAction::ToggleSidebar,
        KeymapAction::LockScreen,
        KeymapAction::ZoomIn,
        KeymapAction::ZoomOut,
        KeymapAction::ZoomReset,
        KeymapAction::NewSshSession,
        KeymapAction::NewLocalShell,
        KeymapAction::ImportSshConfig,
        KeymapAction::OpenDiagnostics,
        KeymapAction::OpenLogs,
        KeymapAction::FindInTerminal,
        KeymapAction::OpenSettings,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtyShortcutSpec {
    pub label: &'static str,
    pub key: &'static str,
    pub modifiers: GpuiModifiers,
}

pub fn default_pty_shortcut_catalog() -> &'static [PtyShortcutSpec] {
    const CTRL: GpuiModifiers = GpuiModifiers {
        control: true,
        alt: false,
        shift: false,
        platform: false,
    };
    &[
        PtyShortcutSpec {
            label: "Ctrl+F",
            key: "f",
            modifiers: CTRL,
        },
        PtyShortcutSpec {
            label: "Ctrl+C",
            key: "c",
            modifiers: CTRL,
        },
        PtyShortcutSpec {
            label: "Ctrl+W",
            key: "w",
            modifiers: CTRL,
        },
        PtyShortcutSpec {
            label: "Ctrl+R",
            key: "r",
            modifiers: CTRL,
        },
    ]
}

pub fn pty_rule_key(key: &str, modifiers: &GpuiModifiers) -> String {
    format!(
        "c{}a{}s{}p{}:{}",
        u8::from(modifiers.control),
        u8::from(modifiers.alt),
        u8::from(modifiers.shift),
        u8::from(modifiers.platform),
        key.to_ascii_lowercase()
    )
}

pub fn palette_action_for(action: KeymapAction) -> Option<PaletteAction> {
    match action {
        KeymapAction::CommandPalette => None,
        KeymapAction::SplitHorizontal => Some(PaletteAction::SplitHorizontal),
        KeymapAction::SplitVertical => Some(PaletteAction::SplitVertical),
        KeymapAction::ToggleSyncInput => Some(PaletteAction::ToggleSyncInput),
        KeymapAction::DisableSyncInput => Some(PaletteAction::DisableSyncInput),
        KeymapAction::LockScreen => Some(PaletteAction::LockScreen),
        KeymapAction::ImportSshConfig => Some(PaletteAction::ImportSshConfig),
        KeymapAction::OpenDiagnostics => Some(PaletteAction::ExportDiagnosticsBundle),
        KeymapAction::OpenLogs => Some(PaletteAction::OpenLogsFolder),
        _ => None,
    }
}

fn e2e_palette_chords() -> Vec<KeyChord> {
    vec![KeyChord::chord("p", true, true, false)]
}

fn default_pty_rules() -> HashMap<String, PtyKeyDisposition> {
    let mut m = HashMap::new();
    // Application find / search in terminal chrome — intercept by default.
    let ctrl_f = GpuiModifiers {
        control: true,
        alt: false,
        shift: false,
        platform: false,
    };
    m.insert(pty_rule_key("f", &ctrl_f), PtyKeyDisposition::InterceptApp);
    m
}

fn validate_chord(_action: &KeymapAction, chord: &KeyChord) -> Result<(), KeymapImportError> {
    if chord.key.trim().is_empty() {
        return Err(KeymapImportError::InvalidChord(
            "key must not be empty".into(),
        ));
    }
    if !chord
        .key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '\\'))
    {
        return Err(KeymapImportError::InvalidChord(format!(
            "unsupported key name `{}`",
            chord.key
        )));
    }
    Ok(())
}

fn settings_chord() -> KeyChord {
    if cfg!(target_os = "macos") {
        KeyChord::chord("comma", false, false, true)
    } else {
        KeyChord::chord("comma", true, false, false)
    }
}

fn preset_bindings(preset: KeymapPresetId) -> Vec<(KeymapAction, KeyChord)> {
    use KeymapAction as A;
    use KeymapPresetId as P;
    let mod_cmd = |key: &str, shift: bool| {
        if cfg!(target_os = "macos") {
            KeyChord::chord(key, false, shift, true)
        } else {
            KeyChord::chord(key, true, shift, false)
        }
    };
    match preset {
        P::WheelTermDefault => vec![
            (A::OpenSettings, settings_chord()),
            (A::CommandPalette, mod_cmd("p", false)),
            (A::SplitHorizontal, mod_cmd("backslash", false)),
            (A::SplitVertical, mod_cmd("backslash", true)),
            (A::ToggleSidebar, mod_cmd("b", false)),
            (A::ToggleSyncInput, mod_cmd("i", true)),
            (A::LockScreen, mod_cmd("l", true)),
            (A::ZoomIn, mod_cmd("equals", false)),
            (A::ZoomOut, mod_cmd("minus", false)),
            (A::ZoomReset, mod_cmd("0", false)),
            (A::FindInTerminal, mod_cmd("f", false)),
            (A::NewSshSession, mod_cmd("n", false)),
            (A::NewLocalShell, mod_cmd("t", false)),
        ],
        P::VsCode => vec![
            (A::OpenSettings, settings_chord()),
            (A::CommandPalette, mod_cmd("p", true)),
            (A::SplitHorizontal, mod_cmd("backslash", false)),
            (A::SplitVertical, mod_cmd("backslash", true)),
            (A::ToggleSidebar, mod_cmd("b", false)),
            (A::ToggleSyncInput, mod_cmd("i", true)),
            (A::LockScreen, mod_cmd("l", true)),
            (A::ZoomIn, mod_cmd("equals", false)),
            (A::ZoomOut, mod_cmd("minus", false)),
            (A::ZoomReset, mod_cmd("0", false)),
        ],
        P::Zed => vec![
            (A::OpenSettings, settings_chord()),
            (A::CommandPalette, mod_cmd("p", true)),
            (A::SplitHorizontal, mod_cmd("backslash", false)),
            (A::SplitVertical, mod_cmd("backslash", true)),
            (A::ToggleSidebar, mod_cmd("b", false)),
            (A::LockScreen, mod_cmd("l", true)),
            (A::ZoomIn, mod_cmd("equals", false)),
            (A::ZoomOut, mod_cmd("minus", false)),
            (A::ZoomReset, mod_cmd("0", false)),
        ],
        P::VisualStudio => vec![
            (A::OpenSettings, settings_chord()),
            (A::CommandPalette, mod_cmd("p", true)),
            (A::SplitHorizontal, KeyChord::chord("k", true, false, false)),
            (A::SplitVertical, KeyChord::chord("k", true, true, false)),
            (A::ToggleSidebar, mod_cmd("b", false)),
            (A::LockScreen, mod_cmd("l", true)),
            (A::ZoomIn, mod_cmd("equals", false)),
            (A::ZoomOut, mod_cmd("minus", false)),
            (A::ZoomReset, mod_cmd("0", false)),
        ],
        P::Eclipse => vec![
            (A::OpenSettings, settings_chord()),
            (A::CommandPalette, mod_cmd("p", true)),
            (A::SplitHorizontal, mod_cmd("backslash", false)),
            (A::SplitVertical, mod_cmd("backslash", true)),
            (A::ToggleSidebar, mod_cmd("b", false)),
            (A::LockScreen, mod_cmd("l", true)),
            (A::ZoomIn, mod_cmd("equals", false)),
            (A::ZoomOut, mod_cmd("minus", false)),
            (A::ZoomReset, mod_cmd("0", false)),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(ctrl: bool, shift: bool) -> GpuiModifiers {
        GpuiModifiers {
            control: ctrl,
            alt: false,
            shift,
            platform: false,
        }
    }

    #[test]
    fn open_settings_chord_in_all_presets() {
        for preset in [
            KeymapPresetId::WheelTermDefault,
            KeymapPresetId::VsCode,
            KeymapPresetId::Zed,
            KeymapPresetId::VisualStudio,
            KeymapPresetId::Eclipse,
        ] {
            let reg = KeymapRegistry::with_preset(preset);
            assert!(
                reg.primary_binding(KeymapAction::OpenSettings).is_some(),
                "missing settings binding for {preset:?}"
            );
        }
    }

    #[test]
    fn five_presets_switch_primary_palette_binding() {
        let mut reg = KeymapRegistry::with_preset(KeymapPresetId::WheelTermDefault);
        assert!(
            !reg.primary_binding(KeymapAction::CommandPalette)
                .unwrap()
                .shift
        );
        reg.set_preset(KeymapPresetId::VsCode);
        assert!(
            reg.primary_binding(KeymapAction::CommandPalette)
                .unwrap()
                .shift
        );
        reg.set_preset(KeymapPresetId::Zed);
        assert!(
            reg.primary_binding(KeymapAction::CommandPalette)
                .unwrap()
                .shift
        );
        reg.set_preset(KeymapPresetId::VisualStudio);
        assert!(
            reg.primary_binding(KeymapAction::CommandPalette)
                .unwrap()
                .shift
        );
        reg.set_preset(KeymapPresetId::Eclipse);
        assert!(
            reg.primary_binding(KeymapAction::CommandPalette)
                .unwrap()
                .shift
        );
    }

    #[test]
    fn override_replaces_primary_while_e2e_alias_remains() {
        let mut reg = KeymapRegistry::default();
        reg.set_override(
            KeymapAction::CommandPalette,
            KeyChord::chord("e", true, false, false),
        );
        let primary = reg.primary_binding(KeymapAction::CommandPalette).unwrap();
        assert_eq!(primary.key, "e");
        let all = reg.bindings_for(KeymapAction::CommandPalette);
        assert!(all.iter().any(|c| c.key == "p" && c.shift && c.ctrl));
    }

    #[test]
    fn split_bindings_on_wheelterm_default() {
        let reg = KeymapRegistry::default();
        let h = reg.primary_binding(KeymapAction::SplitHorizontal).unwrap();
        let v = reg.primary_binding(KeymapAction::SplitVertical).unwrap();
        assert_eq!(h.key, "backslash");
        assert!(!h.shift);
        assert_eq!(v.key, "backslash");
        assert!(v.shift);
    }

    #[test]
    fn ctrl_shift_p_always_resolves_palette() {
        let reg = KeymapRegistry::with_preset(KeymapPresetId::VsCode);
        let action = reg.resolve_global("p", &mods(true, true));
        assert_eq!(action, Some(KeymapAction::CommandPalette));
    }

    #[test]
    fn ctrl_p_default_wheelterm_palette() {
        let reg = KeymapRegistry::default();
        let action = reg.resolve_global("p", &mods(true, false));
        assert_eq!(action, Some(KeymapAction::CommandPalette));
    }

    #[test]
    fn wheelterm_default_ctrl_n_new_ssh_profile() {
        let reg = KeymapRegistry::with_preset(KeymapPresetId::WheelTermDefault);
        assert_eq!(
            reg.resolve_global("n", &mods(true, false)),
            Some(KeymapAction::NewSshSession)
        );
    }

    #[test]
    fn wheelterm_default_ctrl_t_quick_local_shell() {
        let reg = KeymapRegistry::with_preset(KeymapPresetId::WheelTermDefault);
        assert_eq!(
            reg.resolve_global("t", &mods(true, false)),
            Some(KeymapAction::NewLocalShell)
        );
    }

    #[test]
    fn ctrl_f_intercepted_in_terminal_by_default() {
        let reg = KeymapRegistry::default();
        assert!(reg.should_intercept_in_terminal("f", &mods(true, false)));
        assert!(!reg.should_intercept_in_terminal("c", &mods(true, false)));
    }

    #[test]
    fn pty_rules_are_configurable() {
        let mut reg = KeymapRegistry::default();
        let key = pty_rule_key("r", &mods(true, false));
        reg.pty_rules.insert(key, PtyKeyDisposition::InterceptApp);
        assert!(reg.should_intercept_in_terminal("r", &mods(true, false)));
    }

    #[test]
    fn keymap_export_import_round_trip() {
        let mut reg = KeymapRegistry::with_preset(KeymapPresetId::Zed);
        reg.set_override(
            KeymapAction::ToggleSidebar,
            KeyChord::chord("b", true, true, false),
        );
        let json = reg.export_json().unwrap();
        let mut other = KeymapRegistry::default();
        other.import_json(&json).unwrap();
        assert_eq!(other.preset, KeymapPresetId::Zed);
        assert_eq!(
            other.primary_binding(KeymapAction::ToggleSidebar),
            reg.primary_binding(KeymapAction::ToggleSidebar)
        );
    }

    #[test]
    fn keymap_import_rejects_empty_key() {
        let bad = concat!(
            r#"{"preset":"WheelTermDefault","overrides":{"CommandPalette":{"#,
            r#""key":"","ctrl":true,"alt":false,"shift":false,"platform":false}}}}"#
        );
        let mut reg = KeymapRegistry::default();
        assert!(reg.import_json(bad).is_err());
    }
}
