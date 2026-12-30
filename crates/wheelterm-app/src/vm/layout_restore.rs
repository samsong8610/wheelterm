//! Dock layout and open profile list persistence / restore.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use wheelterm_core::ProfileId;

use wheelterm_storage::SqliteProfileStore;

use crate::vm::dock_state::{DockNode, DockSessionRegistry};
use crate::vm::shell_chrome::{ChromeLayoutState, UiZoomState};

pub const WORKSPACE_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PersistedWorkspace {
    pub schema_version: u32,
    pub layout: DockNode,
    pub open_profile_ids: Vec<ProfileId>,
    pub tab_titles: Vec<(Uuid, String)>,
    #[serde(default)]
    pub chrome: ChromeLayoutState,
    #[serde(default)]
    pub ui_zoom: UiZoomState,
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
            open_profile_ids,
            tab_titles,
            chrome: ChromeLayoutState::default(),
            ui_zoom: UiZoomState::new(),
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
        }
    }

    pub fn persist(
        store: &SqliteProfileStore,
        registry: &DockSessionRegistry,
        chrome: &ChromeLayoutState,
        ui_zoom: &UiZoomState,
    ) -> wheelterm_core::CoreResult<()> {
        let mut snap = Self::capture(registry);
        snap.chrome = chrome.clone();
        snap.ui_zoom = *ui_zoom;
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
        }
        let chrome_json = serde_json::to_string(&ChromeBlob {
            chrome: &snap.chrome,
            ui_zoom: &snap.ui_zoom,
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
        }
        let blob: ChromeBlob = serde_json::from_str(&chrome_json)
            .map_err(|e| wheelterm_core::CoreError::Storage(e.to_string()))?;
        Ok(Some(Self::load(PersistedWorkspace {
            schema_version: schema_version as u32,
            layout,
            open_profile_ids,
            tab_titles,
            chrome: blob.chrome,
            ui_zoom: blob.ui_zoom,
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
        )
        .unwrap();
        let loaded = LayoutRestoreController::load_from_store(&store)
            .unwrap()
            .expect("snapshot");
        assert_eq!(loaded.profiles_to_reconnect(), vec![pid]);
    }

    #[test]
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
