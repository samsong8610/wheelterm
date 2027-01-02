//! Dock layout and open profile list persistence / restore.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use wheelterm_core::ProfileId;

use wheelterm_storage::SqliteProfileStore;

use std::collections::HashMap;

use crate::vm::dock_state::{DockNode, DockSessionRegistry};
use crate::vm::keymap_registry::{
    KeyChord, KeymapAction, KeymapPresetId, KeymapRegistry, PtyKeyDisposition,
};
use crate::vm::shell_chrome::{ChromeLayoutState, UiZoomState};
use crate::vm::theme_tokens::{ThemeLoader, ThemeSelection, WHEELTERM_LIGHT_ID};

pub const WORKSPACE_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersistedWorkspace {
    pub schema_version: u32,
    pub layout: DockNode,
    /// Which split pane receives new terminal tabs after restore.
    #[serde(default)]
    pub tab_focus_path: Vec<usize>,
    pub open_profile_ids: Vec<ProfileId>,
    pub tab_titles: Vec<(Uuid, String)>,
    #[serde(default)]
    pub chrome: ChromeLayoutState,
    #[serde(default)]
    pub ui_zoom: UiZoomState,
    #[serde(default)]
    pub theme_selection: ThemeSelection,
    #[serde(default = "default_keymap_preset")]
    pub keymap_preset: KeymapPresetId,
    #[serde(default)]
    pub keymap_overrides: HashMap<KeymapAction, KeyChord>,
    #[serde(default)]
    pub pty_rules: HashMap<String, PtyKeyDisposition>,
}

fn default_keymap_preset() -> KeymapPresetId {
    KeymapPresetId::WheelTermDefault
}

/// Appearance + keymap persistence alongside chrome layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiPreferences {
    pub theme_selection: ThemeSelection,
    pub keymap_preset: KeymapPresetId,
    pub keymap_overrides: HashMap<KeymapAction, KeyChord>,
    #[serde(default)]
    pub pty_rules: HashMap<String, PtyKeyDisposition>,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme_selection: ThemeSelection::default(),
            keymap_preset: KeymapPresetId::WheelTermDefault,
            keymap_overrides: HashMap::new(),
            pty_rules: HashMap::new(),
        }
    }
}

impl UiPreferences {
    pub fn apply_to_keymap(&self, keymap: &mut KeymapRegistry) {
        *keymap = KeymapRegistry::with_preset(self.keymap_preset);
        for (action, chord) in &self.keymap_overrides {
            keymap.set_override(*action, chord.clone());
        }
        if !self.pty_rules.is_empty() {
            keymap.pty_rules = self.pty_rules.clone();
        }
    }

    pub fn capture_from(keymap: &KeymapRegistry, theme_loader: &ThemeLoader) -> Self {
        Self {
            theme_selection: theme_loader.selection.clone(),
            keymap_preset: keymap.preset,
            keymap_overrides: keymap.overrides.clone(),
            pty_rules: keymap.pty_rules.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconnectPolicy {
    Always,
    AskUser,
    Never,
}

#[derive(Debug, Default)]
pub struct LayoutRestoreController {
    pub snapshot: Option<PersistedWorkspace>,
    pub user_confirmed_reconnect: bool,
}

impl LayoutRestoreController {
    pub fn capture(registry: &DockSessionRegistry) -> PersistedWorkspace {
        let open_profile_ids: Vec<ProfileId> = registry
            .tabs
            .values()
            .map(|t| t.profile_id)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        let tab_titles = registry
            .tabs
            .iter()
            .map(|(id, tab)| (*id, tab.title.clone()))
            .collect();
        PersistedWorkspace {
            schema_version: WORKSPACE_SCHEMA_VERSION,
            layout: registry.layout.clone(),
            tab_focus_path: registry.tab_focus_path.clone(),
            open_profile_ids,
            tab_titles,
            chrome: ChromeLayoutState::default(),
            ui_zoom: UiZoomState::new(),
            theme_selection: ThemeSelection::default(),
            keymap_preset: KeymapPresetId::WheelTermDefault,
            keymap_overrides: HashMap::new(),
            pty_rules: HashMap::new(),
        }
    }

    pub fn load(snapshot: PersistedWorkspace) -> Self {
        Self {
            snapshot: Some(snapshot),
            user_confirmed_reconnect: false,
        }
    }

    pub fn should_offer_reconnect(&self, policy: ReconnectPolicy) -> bool {
        let Some(snap) = &self.snapshot else {
            return false;
        };
        if snap.open_profile_ids.is_empty() {
            return false;
        }
        match policy {
            ReconnectPolicy::Always => true,
            ReconnectPolicy::Never => false,
            ReconnectPolicy::AskUser => self.user_confirmed_reconnect,
        }
    }

    pub fn profiles_to_reconnect(&self) -> Vec<ProfileId> {
        self.snapshot
            .as_ref()
            .map(|s| s.open_profile_ids.clone())
            .unwrap_or_default()
    }

    pub fn apply_layout_to(&self, registry: &mut DockSessionRegistry) {
        if let Some(snap) = &self.snapshot {
            registry.layout = snap.layout.clone();
            registry.tab_focus_path = snap.tab_focus_path.clone();
        }
    }

    pub fn persist(
        store: &SqliteProfileStore,
        registry: &DockSessionRegistry,
        chrome: &ChromeLayoutState,
        ui_zoom: &UiZoomState,
        ui_prefs: &UiPreferences,
    ) -> wheelterm_core::CoreResult<()> {
        let mut snap = Self::capture(registry);
        snap.chrome = chrome.clone();
        snap.ui_zoom = *ui_zoom;
        snap.theme_selection = ui_prefs.theme_selection.clone();
        snap.keymap_preset = ui_prefs.keymap_preset;
        snap.keymap_overrides = ui_prefs.keymap_overrides.clone();
        snap.pty_rules = ui_prefs.pty_rules.clone();
        let layout_json = serde_json::to_string(&snap.layout)
            .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
        let profiles_json = serde_json::to_string(&snap.open_profile_ids)
            .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
        let titles_json = serde_json::to_string(&snap.tab_titles)
            .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
        #[derive(Serialize)]
        struct ChromeBlob<'a> {
            chrome: &'a ChromeLayoutState,
            ui_zoom: &'a UiZoomState,
            theme_selection: &'a ThemeSelection,
            keymap_preset: KeymapPresetId,
            keymap_overrides: &'a HashMap<KeymapAction, KeyChord>,
            pty_rules: &'a HashMap<String, PtyKeyDisposition>,
        }
        let chrome_json = serde_json::to_string(&ChromeBlob {
            chrome: &snap.chrome,
            ui_zoom: &snap.ui_zoom,
            theme_selection: &snap.theme_selection,
            keymap_preset: snap.keymap_preset,
            keymap_overrides: &snap.keymap_overrides,
            pty_rules: &snap.pty_rules,
        })
        .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
        store.save_workspace_layout(
            &layout_json,
            &profiles_json,
            &titles_json,
            &chrome_json,
            snap.schema_version as i32,
        )
    }

    pub fn load_from_store(store: &SqliteProfileStore) -> wheelterm_core::CoreResult<Option<Self>> {
        let Some((layout_json, profiles_json, titles_json, chrome_json, schema_version)) =
            store.load_workspace_layout()?
        else {
            return Ok(None);
        };
        let layout: DockNode = serde_json::from_str(&layout_json)
            .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
        let open_profile_ids: Vec<ProfileId> = serde_json::from_str(&profiles_json)
            .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
        let tab_titles: Vec<(Uuid, String)> = serde_json::from_str(&titles_json)
            .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
        #[derive(Deserialize)]
        struct ChromeBlob {
            #[serde(default)]
            chrome: ChromeLayoutState,
            #[serde(default)]
            ui_zoom: UiZoomState,
            #[serde(default)]
            theme_selection: ThemeSelection,
            #[serde(default = "default_keymap_preset")]
            keymap_preset: KeymapPresetId,
            #[serde(default)]
            keymap_overrides: HashMap<KeymapAction, KeyChord>,
            #[serde(default)]
            pty_rules: HashMap<String, PtyKeyDisposition>,
        }
        let blob: ChromeBlob = match serde_json::from_str(&chrome_json) {
            Ok(b) => b,
            Err(_) => {
                #[derive(Deserialize)]
                struct LegacyChromeBlob {
                    #[serde(default)]
                    chrome: ChromeLayoutState,
                    #[serde(default)]
                    ui_zoom: UiZoomState,
                }
                let legacy: LegacyChromeBlob = serde_json::from_str(&chrome_json)
                    .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
                ChromeBlob {
                    chrome: legacy.chrome,
                    ui_zoom: legacy.ui_zoom,
                    theme_selection: ThemeSelection::default(),
                    keymap_preset: KeymapPresetId::WheelTermDefault,
                    keymap_overrides: HashMap::new(),
                    pty_rules: HashMap::new(),
                }
            }
        };
        Ok(Some(Self::load(PersistedWorkspace {
            schema_version: schema_version as u32,
            layout,
            tab_focus_path: Vec::new(),
            open_profile_ids,
            tab_titles,
            chrome: blob.chrome,
            ui_zoom: blob.ui_zoom,
            theme_selection: blob.theme_selection,
            keymap_preset: blob.keymap_preset,
            keymap_overrides: blob.keymap_overrides,
            pty_rules: blob.pty_rules,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_and_roundtrip_json() {
        let pid = Uuid::new_v4();
        let mut reg = DockSessionRegistry::default();
        reg.open_tab(pid, "web-1");
        let snap = LayoutRestoreController::capture(&reg);
        let json = serde_json::to_string(&snap).unwrap();
        let back: PersistedWorkspace = serde_json::from_str(&json).unwrap();
        assert_eq!(snap.open_profile_ids, back.open_profile_ids);
        assert_eq!(snap.layout, back.layout);
    }

    #[test]
    fn persist_and_load_from_sqlite() {
        let store = SqliteProfileStore::memory().unwrap();
        let pid = Uuid::new_v4();
        let mut reg = DockSessionRegistry::default();
        reg.open_tab(pid, "persist-me");
        LayoutRestoreController::persist(
            &store,
            &reg,
            &ChromeLayoutState::default(),
            &UiZoomState::new(),
            &UiPreferences::default(),
        )
        .unwrap();
        let loaded = LayoutRestoreController::load_from_store(&store)
            .unwrap()
            .expect("snapshot");
        assert_eq!(loaded.profiles_to_reconnect(), vec![pid]);
    }

    #[test]
    fn pty_rules_persist_in_sqlite() {
        let store = SqliteProfileStore::memory().unwrap();
        let pid = Uuid::new_v4();
        let mut reg = DockSessionRegistry::default();
        reg.open_tab(pid, "pty");
        let mut prefs = UiPreferences::default();
        prefs
            .pty_rules
            .insert("c1a0s0p0:c".into(), PtyKeyDisposition::InterceptApp);
        LayoutRestoreController::persist(
            &store,
            &reg,
            &ChromeLayoutState::default(),
            &UiZoomState::new(),
            &prefs,
        )
        .unwrap();
        let loaded = LayoutRestoreController::load_from_store(&store)
            .unwrap()
            .expect("snapshot");
        let snap = loaded.snapshot.expect("snap");
        assert_eq!(
            snap.pty_rules.get("c1a0s0p0:c"),
            Some(&PtyKeyDisposition::InterceptApp)
        );
    }

    fn ui_prefs_round_trip_in_workspace_json() {
        let pid = Uuid::new_v4();
        let mut reg = DockSessionRegistry::default();
        reg.open_tab(pid, "prefs");
        let mut snap = LayoutRestoreController::capture(&reg);
        snap.theme_selection.active_id = WHEELTERM_LIGHT_ID.to_string();
        snap.keymap_preset = KeymapPresetId::VsCode;
        let json = serde_json::to_string(&snap).unwrap();
        let back: PersistedWorkspace = serde_json::from_str(&json).unwrap();
        assert_eq!(back.theme_selection.active_id, WHEELTERM_LIGHT_ID);
        assert_eq!(back.keymap_preset, KeymapPresetId::VsCode);
    }

    fn reconnect_policy_respects_user_confirm() {
        let pid = Uuid::new_v4();
        let mut reg = DockSessionRegistry::default();
        reg.open_tab(pid, "x");
        let snap = LayoutRestoreController::capture(&reg);
        let ctrl = LayoutRestoreController::load(snap);
        assert!(!ctrl.should_offer_reconnect(ReconnectPolicy::AskUser));
        let mut confirmed = LayoutRestoreController {
            user_confirmed_reconnect: true,
            ..ctrl
        };
        assert!(confirmed.should_offer_reconnect(ReconnectPolicy::AskUser));
        confirmed.snapshot = None;
        assert!(!confirmed.should_offer_reconnect(ReconnectPolicy::Always));
    }
}
