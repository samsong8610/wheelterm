//! Synchronized input groups — broadcast keystrokes/paste to multiple terminal slots.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::vm::dock_state::TabId;

pub type SyncGroupId = Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncIndicator {
    pub active: bool,
    pub member_count: usize,
}

#[derive(Debug, Default)]
pub struct SyncInputRegistry {
    groups: HashMap<SyncGroupId, HashSet<TabId>>,
    tab_to_group: HashMap<TabId, SyncGroupId>,
    enabled_groups: HashSet<SyncGroupId>,
    focused_tab: Option<TabId>,
}

impl SyncInputRegistry {
    pub fn focus_tab(&mut self, tab_id: TabId) {
        self.focused_tab = Some(tab_id);
    }

    pub fn create_group_for_tabs(&mut self, tabs: &[TabId]) -> SyncGroupId {
        let id = Uuid::new_v4();
        let mut set = HashSet::new();
        for tab in tabs {
            if let Some(old) = self.tab_to_group.remove(tab) {
                if let Some(g) = self.groups.get_mut(&old) {
                    g.remove(tab);
                }
            }
            set.insert(*tab);
            self.tab_to_group.insert(*tab, id);
        }
        self.groups.insert(id, set);
        id
    }

    pub fn add_tab_to_group(&mut self, tab_id: TabId, group_id: SyncGroupId) {
        if let Some(old) = self.tab_to_group.remove(&tab_id) {
            if let Some(g) = self.groups.get_mut(&old) {
                g.remove(&tab_id);
            }
        }
        self.groups.entry(group_id).or_default().insert(tab_id);
        self.tab_to_group.insert(tab_id, group_id);
    }

    pub fn remove_tab(&mut self, tab_id: TabId) {
        if let Some(group) = self.tab_to_group.remove(&tab_id) {
            if let Some(g) = self.groups.get_mut(&group) {
                g.remove(&tab_id);
                if g.is_empty() {
                    self.groups.remove(&group);
                    self.enabled_groups.remove(&group);
                }
            }
        }
        if self.focused_tab == Some(tab_id) {
            self.focused_tab = None;
        }
    }

    pub fn set_sync_enabled(&mut self, group_id: SyncGroupId, on: bool) {
        if on {
            self.enabled_groups.insert(group_id);
        } else {
            self.enabled_groups.remove(&group_id);
        }
    }

    /// One-click disable for the focused tab's sync group.
    pub fn focused_tab(&self) -> Option<TabId> {
        self.focused_tab
    }

    pub fn toggle_sync_for_focused(&mut self) -> bool {
        let Some(tab) = self.focused_tab else {
            return false;
        };
        let Some(group) = self.tab_to_group.get(&tab).copied() else {
            return false;
        };
        let enable = !self.enabled_groups.contains(&group);
        self.set_sync_enabled(group, enable);
        enable
    }

    pub fn disable_sync_for_focused(&mut self) -> bool {
        let Some(tab) = self.focused_tab else {
            return false;
        };
        let Some(group) = self.tab_to_group.get(&tab).copied() else {
            return false;
        };
        self.enabled_groups.remove(&group);
        true
    }

    pub fn indicator_for_focused(&self) -> SyncIndicator {
        let Some(tab) = self.focused_tab else {
            return SyncIndicator {
                active: false,
                member_count: 0,
            };
        };
        self.indicator_for_tab(tab)
    }

    pub fn indicator_for_tab(&self, tab_id: TabId) -> SyncIndicator {
        let Some(group) = self.tab_to_group.get(&tab_id).copied() else {
            return SyncIndicator {
                active: false,
                member_count: 0,
            };
        };
        let count = self.groups.get(&group).map(|s| s.len()).unwrap_or(0);
        SyncIndicator {
            active: self.enabled_groups.contains(&group) && count > 1,
            member_count: count,
        }
    }

    pub fn broadcast_slots(
        &self,
        source_tab: TabId,
        tab_slots: &HashMap<TabId, usize>,
    ) -> Vec<usize> {
        let Some(group_id) = self.tab_to_group.get(&source_tab).copied() else {
            return self.single_slot(source_tab, tab_slots);
        };
        if !self.enabled_groups.contains(&group_id) {
            return self.single_slot(source_tab, tab_slots);
        }
        let Some(members) = self.groups.get(&group_id) else {
            return self.single_slot(source_tab, tab_slots);
        };
        let mut slots = Vec::new();
        for tab_id in members {
            if let Some(slot) = tab_slots.get(tab_id) {
                slots.push(*slot);
            }
        }
        slots.sort_unstable();
        slots.dedup();
        if slots.is_empty() {
            self.single_slot(source_tab, tab_slots)
        } else {
            slots
        }
    }

    fn single_slot(&self, tab_id: TabId, tab_slots: &HashMap<TabId, usize>) -> Vec<usize> {
        tab_slots.get(&tab_id).copied().into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::dock_state::DockSessionRegistry;

    #[test]
    fn broadcasts_to_all_group_slots_when_enabled() {
        let pid = Uuid::new_v4();
        let mut dock = DockSessionRegistry::default();
        let t1 = dock.open_tab(pid, "a");
        let t2 = dock.open_tab(pid, "b");
        let tab_slots = HashMap::from([(t1, 0), (t2, 1)]);
        let mut sync = SyncInputRegistry::default();
        let group = sync.create_group_for_tabs(&[t1, t2]);
        sync.set_sync_enabled(group, true);
        sync.focus_tab(t1);
        let slots = sync.broadcast_slots(t1, &tab_slots);
        assert_eq!(slots.len(), 2);
        assert!(slots.contains(&0));
        assert!(slots.contains(&1));
    }

    #[test]
    fn disabled_sync_only_sends_to_source() {
        let pid = Uuid::new_v4();
        let mut dock = DockSessionRegistry::default();
        let t1 = dock.open_tab(pid, "a");
        let t2 = dock.open_tab(pid, "b");
        let tab_slots = HashMap::from([(t1, 0), (t2, 1)]);
        let mut sync = SyncInputRegistry::default();
        let group = sync.create_group_for_tabs(&[t1, t2]);
        sync.set_sync_enabled(group, false);
        let slots = sync.broadcast_slots(t1, &tab_slots);
        assert_eq!(slots, vec![0]);
    }

    #[test]
    fn disable_focused_turns_off_indicator() {
        let pid = Uuid::new_v4();
        let mut dock = DockSessionRegistry::default();
        let t1 = dock.open_tab(pid, "a");
        let t2 = dock.open_tab(pid, "b");
        let mut sync = SyncInputRegistry::default();
        let group = sync.create_group_for_tabs(&[t1, t2]);
        sync.set_sync_enabled(group, true);
        sync.focus_tab(t1);
        assert!(sync.indicator_for_focused().active);
        sync.disable_sync_for_focused();
        assert!(!sync.indicator_for_focused().active);
    }
}
