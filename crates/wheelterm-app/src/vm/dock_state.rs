//! Dock tab / split bookkeeping and connection multiplexing handles.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use wheelterm_core::ProfileId;

pub type TabId = Uuid;
pub type ConnectionKey = ProfileId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DockNode {
    Split {
        axis: SplitAxis,
        ratio: f32,
        first: Box<DockNode>,
        second: Box<DockNode>,
    },
    Tabs {
        active: usize,
        tab_ids: Vec<TabId>,
    },
}

impl Default for DockNode {
    fn default() -> Self {
        Self::Tabs {
            active: 0,
            tab_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TerminalTab {
    pub id: TabId,
    pub title: String,
    pub profile_id: ProfileId,
    pub connection_key: ConnectionKey,
    pub slot: usize,
}

#[derive(Debug, Default)]
pub struct DockSessionRegistry {
    pub layout: DockNode,
    pub tabs: HashMap<TabId, TerminalTab>,
    pub next_slot: usize,
    /// Path into split nodes (`0` = first child, `1` = second) for the tab group that receives new tabs.
    pub tab_focus_path: Vec<usize>,
    /// Profile id → live multiplexed SSH session id on worker thread.
    pub connections: HashMap<ConnectionKey, Uuid>,
}

impl DockSessionRegistry {
    pub fn register_connection(&mut self, profile_id: ProfileId, session_id: Uuid) {
        self.connections.insert(profile_id, session_id);
    }

    pub fn connection_for_profile(&self, profile_id: ProfileId) -> Option<Uuid> {
        self.connections.get(&profile_id).copied()
    }

    pub fn has_connection(&self, profile_id: ProfileId) -> bool {
        self.connections.contains_key(&profile_id)
    }

    pub fn open_tab(&mut self, profile_id: ProfileId, title: impl Into<String>) -> TabId {
        let id = Uuid::new_v4();
        let slot = self.next_slot;
        self.next_slot += 1;
        let tab = TerminalTab {
            id,
            title: title.into(),
            profile_id,
            connection_key: profile_id,
            slot,
        };
        self.tabs.insert(id, tab);
        self.push_tab_to_layout(id);
        id
    }

    pub fn close_tab(&mut self, tab_id: TabId) -> Option<TerminalTab> {
        self.remove_tab_from_layout(&tab_id);
        self.tabs.remove(&tab_id)
    }

    pub fn tabs_for_connection(&self, profile_id: ProfileId) -> Vec<TabId> {
        self.tabs
            .values()
            .filter(|t| t.connection_key == profile_id)
            .map(|t| t.id)
            .collect()
    }

    pub fn tab_id_for_slot(&self, slot: usize) -> Option<TabId> {
        self.tabs.values().find(|t| t.slot == slot).map(|t| t.id)
    }

    pub fn clear_connection_if_unused(&mut self, profile_id: ProfileId) -> bool {
        if self.tabs_for_connection(profile_id).is_empty() {
            self.connections.remove(&profile_id).is_some()
        } else {
            false
        }
    }

    fn push_tab_to_layout(&mut self, tab_id: TabId) {
        push_tab_id(&mut self.layout, &self.tab_focus_path, tab_id);
    }

    fn remove_tab_from_layout(&mut self, tab_id: &TabId) {
        remove_tab_id(&mut self.layout, tab_id);
    }

    /// Split the tab group at `tab_focus_path`, placing the new empty pane on the right/bottom.
    pub fn split_focused_pane(&mut self, axis: SplitAxis) {
        let focus_path = self.tab_focus_path.clone();
        split_node_at_path(&mut self.layout, &focus_path, axis);
        self.tab_focus_path = append_second_child(focus_path);
    }

    pub fn set_tab_focus_path(&mut self, path: Vec<usize>) {
        self.tab_focus_path = path;
    }
}

fn append_second_child(mut path: Vec<usize>) -> Vec<usize> {
    path.push(1);
    path
}

fn split_node_at_path(node: &mut DockNode, path: &[usize], axis: SplitAxis) {
    if path.is_empty() {
        let old = std::mem::take(node);
        *node = DockNode::Split {
            axis,
            ratio: 0.5,
            first: Box::new(old),
            second: Box::new(DockNode::default()),
        };
        return;
    }
    match node {
        DockNode::Split { first, second, .. } => {
            let step = path[0];
            let rest = &path[1..];
            if step == 0 {
                split_node_at_path(first, rest, axis);
            } else {
                split_node_at_path(second, rest, axis);
            }
        }
        DockNode::Tabs { .. } => {
            let old = std::mem::take(node);
            *node = DockNode::Split {
                axis,
                ratio: 0.5,
                first: Box::new(old),
                second: Box::new(DockNode::default()),
            };
        }
    }
}

fn push_tab_id(node: &mut DockNode, focus_path: &[usize], tab_id: TabId) {
    if focus_path.is_empty() {
        match node {
            DockNode::Tabs { tab_ids, active } => {
                tab_ids.push(tab_id);
                *active = tab_ids.len().saturating_sub(1);
            }
            DockNode::Split { first, .. } => push_tab_id(first, focus_path, tab_id),
        }
        return;
    }
    match node {
        DockNode::Split { first, second, .. } => {
            if focus_path[0] == 0 {
                push_tab_id(first, &focus_path[1..], tab_id);
            } else {
                push_tab_id(second, &focus_path[1..], tab_id);
            }
        }
        DockNode::Tabs { tab_ids, active } => {
            tab_ids.push(tab_id);
            *active = tab_ids.len().saturating_sub(1);
        }
    }
}

/// Whether the tabs node at `focus_path` has no terminal tabs (welcome-only empty pane).
pub fn tabs_at_path_are_empty(node: &DockNode, focus_path: &[usize]) -> bool {
    match tabs_node_at_path(node, focus_path) {
        Some(DockNode::Tabs { tab_ids, .. }) => tab_ids.is_empty(),
        _ => false,
    }
}

fn tabs_node_at_path<'a>(node: &'a DockNode, path: &[usize]) -> Option<&'a DockNode> {
    if path.is_empty() {
        return Some(node);
    }
    match node {
        DockNode::Split { first, second, .. } => {
            if path[0] == 0 {
                tabs_node_at_path(first, &path[1..])
            } else {
                tabs_node_at_path(second, &path[1..])
            }
        }
        other => Some(other),
    }
}

/// GPUI tab bar panel index when panel `0` is the Welcome placeholder and terminal tabs follow.
pub fn dock_panel_active_index(tabs_active: usize, terminal_tab_count: usize) -> usize {
    if terminal_tab_count == 0 {
        0
    } else {
        1 + tabs_active.min(terminal_tab_count.saturating_sub(1))
    }
}

fn remove_tab_id(node: &mut DockNode, tab_id: &TabId) {
    match node {
        DockNode::Tabs { tab_ids, active } => {
            if let Some(pos) = tab_ids.iter().position(|id| id == tab_id) {
                tab_ids.remove(pos);
                *active = (*active).min(tab_ids.len().saturating_sub(1));
            }
        }
        DockNode::Split { first, second, .. } => {
            remove_tab_id(first, tab_id);
            remove_tab_id(second, tab_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_lifecycle_and_connection_reuse() {
        let pid = Uuid::new_v4();
        let mut reg = DockSessionRegistry::default();
        let sid = Uuid::new_v4();
        reg.register_connection(pid, sid);
        let t1 = reg.open_tab(pid, "shell-1");
        let t2 = reg.open_tab(pid, "shell-2");
        assert_ne!(t1, t2);
        assert_eq!(reg.tabs_for_connection(pid).len(), 2);
        reg.close_tab(t1);
        assert_eq!(reg.tabs_for_connection(pid).len(), 1);
        reg.close_tab(t2);
        assert!(reg.clear_connection_if_unused(pid));
        assert!(!reg.has_connection(pid));
    }

    #[test]
    fn dock_panel_active_index_accounts_for_welcome() {
        assert_eq!(dock_panel_active_index(0, 0), 0);
        assert_eq!(dock_panel_active_index(0, 1), 1);
        assert_eq!(dock_panel_active_index(0, 3), 1);
        assert_eq!(dock_panel_active_index(2, 3), 3);
        assert_eq!(dock_panel_active_index(99, 2), 2);
    }

    #[test]
    fn split_focused_pane_adds_empty_second_child() {
        let mut reg = DockSessionRegistry::default();
        reg.split_focused_pane(SplitAxis::Horizontal);
        assert!(matches!(
            reg.layout,
            DockNode::Split {
                axis: SplitAxis::Horizontal,
                ..
            }
        ));
        assert_eq!(reg.tab_focus_path, vec![1]);
        assert!(tabs_at_path_are_empty(&reg.layout, &reg.tab_focus_path));
    }

    #[test]
    fn new_tab_opens_in_focused_pane() {
        let pid = Uuid::new_v4();
        let mut reg = DockSessionRegistry::default();
        reg.split_focused_pane(SplitAxis::Horizontal);
        reg.tab_focus_path = vec![0];
        let left = reg.open_tab(pid, "left");
        reg.tab_focus_path = vec![1];
        let right = reg.open_tab(pid, "right");
        let left_tabs = tabs_node_at_path(&reg.layout, &[0]).unwrap();
        let right_tabs = tabs_node_at_path(&reg.layout, &[1]).unwrap();
        match left_tabs {
            DockNode::Tabs { tab_ids, .. } => assert_eq!(tab_ids, &[left]),
            _ => panic!("expected tabs in first pane"),
        }
        match right_tabs {
            DockNode::Tabs { tab_ids, .. } => assert_eq!(tab_ids, &[right]),
            _ => panic!("expected tabs in second pane"),
        }
    }
}
