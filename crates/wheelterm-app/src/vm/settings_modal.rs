//! Unified settings dialog state (theme, keymap, PTY shortcuts, zoom).

use serde::{Deserialize, Serialize};

use super::keymap_registry::{
    default_pty_shortcut_catalog, pty_rule_key, GpuiModifiers, KeymapPresetId, KeymapRegistry,
    PtyKeyDisposition, PtyShortcutSpec,
};
use super::shell_chrome::UiZoomState;
use super::theme_tokens::ThemeSelection;

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsModalState {
    pub open: bool,
    pub theme_selection: ThemeSelection,
    pub keymap_preset: KeymapPresetId,
    pub pty_rules: std::collections::HashMap<String, PtyKeyDisposition>,
    pub zoom: UiZoomState,
}

impl SettingsModalState {
    pub fn open_from_app(
        theme_selection: &ThemeSelection,
        keymap: &KeymapRegistry,
        zoom: UiZoomState,
    ) -> Self {
        Self {
            open: true,
            theme_selection: theme_selection.clone(),
            keymap_preset: keymap.preset,
            pty_rules: keymap.pty_rules.clone(),
            zoom,
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn catalog(&self) -> &'static [PtyShortcutSpec] {
        default_pty_shortcut_catalog()
    }

    pub fn pty_disposition_for(&self, spec: &PtyShortcutSpec) -> PtyKeyDisposition {
        let key = pty_rule_key(spec.key, &spec.modifiers);
        self.pty_rules
            .get(&key)
            .copied()
            .unwrap_or(PtyKeyDisposition::PassToPty)
    }

    pub fn toggle_pty_rule(&mut self, spec: &PtyShortcutSpec) {
        let key = pty_rule_key(spec.key, &spec.modifiers);
        let next = match self.pty_disposition_for(spec) {
            PtyKeyDisposition::PassToPty => PtyKeyDisposition::InterceptApp,
            PtyKeyDisposition::InterceptApp => PtyKeyDisposition::PassToPty,
        };
        self.pty_rules.insert(key, next);
    }

    pub fn set_preset(&mut self, preset: KeymapPresetId) {
        self.keymap_preset = preset;
    }

    pub fn apply_to_keymap(&self, keymap: &mut KeymapRegistry) {
        keymap.set_preset(self.keymap_preset);
        keymap.pty_rules = self.pty_rules.clone();
    }

    pub fn zoom_in(&mut self) {
        self.zoom.zoom_in();
    }

    pub fn zoom_out(&mut self) {
        self.zoom.zoom_out();
    }

    pub fn zoom_reset(&mut self) {
        self.zoom.reset();
    }

    pub fn snapshot_prefs(&self) -> SettingsPersistSnapshot {
        SettingsPersistSnapshot {
            theme_selection: self.theme_selection.clone(),
            keymap_preset: self.keymap_preset,
            pty_rules: self.pty_rules.clone(),
            ui_zoom: self.zoom,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingsPersistSnapshot {
    pub theme_selection: ThemeSelection,
    pub keymap_preset: KeymapPresetId,
    pub pty_rules: std::collections::HashMap<String, PtyKeyDisposition>,
    pub ui_zoom: UiZoomState,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{pty_rule_key, KeymapRegistry};

    #[test]
    fn open_captures_keymap_pty_rules() {
        let mut km = KeymapRegistry::default();
        let key = pty_rule_key(
            "c",
            &GpuiModifiers {
                control: true,
                alt: false,
                shift: false,
                platform: false,
            },
        );
        km.pty_rules
            .insert(key.clone(), PtyKeyDisposition::InterceptApp);
        let modal =
            SettingsModalState::open_from_app(&ThemeSelection::default(), &km, UiZoomState::new());
        assert_eq!(
            modal.pty_rules.get(&key),
            Some(&PtyKeyDisposition::InterceptApp)
        );
    }

    #[test]
    fn toggle_pty_rule_flips_disposition() {
        let mut modal = SettingsModalState::open_from_app(
            &ThemeSelection::default(),
            &KeymapRegistry::default(),
            UiZoomState::new(),
        );
        let spec = default_pty_shortcut_catalog()[0];
        let before = modal.pty_disposition_for(&spec);
        modal.toggle_pty_rule(&spec);
        assert_ne!(before, modal.pty_disposition_for(&spec));
    }
}
