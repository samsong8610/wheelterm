//! Context menu surfaces and action enablement (headless).

use uuid::Uuid;
use wheelterm_core::ProfileId;

use crate::vm::keymap_registry::{KeymapAction, KeymapRegistry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextMenuSurface {
    SessionProfile {
        profile_id: ProfileId,
    },
    SessionGroup {
        group_id: Uuid,
    },
    SessionBlank,
    TabHeader {
        tab_id: Uuid,
    },
    TerminalCanvas {
        has_selection: bool,
        session_logging: bool,
    },
    TunnelRow {
        row_index: usize,
        running: bool,
        has_address: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContextMenuActionId {
    SessionConnect,
    SessionEdit,
    SessionDuplicate,
    SessionDelete,
    GroupExpand,
    GroupCollapse,
    GroupNewSsh,
    BlankNewSsh,
    BlankNewSerial,
    BlankNewLocalShell,
    BlankExpandAll,
    BlankCollapseAll,
    TabDuplicateSession,
    TabSplitRight,
    TabSplitDown,
    TabToggleSyncInput,
    TabClose,
    TabCloseOthers,
    TermCopy,
    TermPaste,
    TermClearScreen,
    TermFind,
    TermStartSessionLog,
    TermStopSessionLog,
    TunnelStart,
    TunnelStop,
    TunnelCopyAddress,
    TunnelDelete,
}

#[derive(Debug, Clone)]
pub struct ContextMenuItem {
    pub id: ContextMenuActionId,
    pub label: &'static str,
    pub enabled: bool,
    pub shortcut_hint: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupExpansionState {
    Expanded,
    Collapsed,
}

pub fn items_for_surface(
    surface: ContextMenuSurface,
    keymap: &KeymapRegistry,
    macos: bool,
    group_state: Option<GroupExpansionState>,
) -> Vec<ContextMenuItem> {
    match surface {
        ContextMenuSurface::SessionProfile { .. } => vec![
            item(ContextMenuActionId::SessionConnect, "Connect", true, None),
            item(ContextMenuActionId::SessionEdit, "Edit", true, None),
            item(
                ContextMenuActionId::SessionDuplicate,
                "Duplicate",
                true,
                None,
            ),
            item(ContextMenuActionId::SessionDelete, "Delete", true, None),
        ],
        ContextMenuSurface::SessionGroup { .. } => {
            let (expand_label, expand_id, collapse_label, collapse_id) = match group_state {
                Some(GroupExpansionState::Collapsed) => (
                    "Expand",
                    ContextMenuActionId::GroupExpand,
                    "Collapse",
                    ContextMenuActionId::GroupCollapse,
                ),
                _ => (
                    "Expand",
                    ContextMenuActionId::GroupExpand,
                    "Collapse",
                    ContextMenuActionId::GroupCollapse,
                ),
            };
            vec![
                item(expand_id, expand_label, true, None),
                item(collapse_id, collapse_label, true, None),
                item(
                    ContextMenuActionId::GroupNewSsh,
                    "New SSH in this group",
                    true,
                    None,
                ),
            ]
        }
        ContextMenuSurface::SessionBlank => vec![
            item(ContextMenuActionId::BlankNewSsh, "New SSH", true, None),
            item(
                ContextMenuActionId::BlankNewSerial,
                "New Serial",
                true,
                None,
            ),
            item(
                ContextMenuActionId::BlankNewLocalShell,
                "New Local Shell",
                true,
                None,
            ),
            item(
                ContextMenuActionId::BlankExpandAll,
                "Expand All",
                true,
                None,
            ),
            item(
                ContextMenuActionId::BlankCollapseAll,
                "Collapse All",
                true,
                None,
            ),
        ],
        ContextMenuSurface::TabHeader { .. } => vec![
            item(
                ContextMenuActionId::TabDuplicateSession,
                "Duplicate Session",
                true,
                None,
            ),
            item(
                ContextMenuActionId::TabSplitRight,
                "Split Right",
                true,
                Some(keymap.tooltip_label(KeymapAction::SplitHorizontal, macos)),
            ),
            item(
                ContextMenuActionId::TabSplitDown,
                "Split Down",
                true,
                Some(keymap.tooltip_label(KeymapAction::SplitVertical, macos)),
            ),
            item(
                ContextMenuActionId::TabToggleSyncInput,
                "Toggle Sync Input",
                true,
                Some(keymap.tooltip_label(KeymapAction::ToggleSyncInput, macos)),
            ),
            item(ContextMenuActionId::TabClose, "Close Tab", true, None),
            item(
                ContextMenuActionId::TabCloseOthers,
                "Close Other Tabs",
                true,
                None,
            ),
        ],
        ContextMenuSurface::TerminalCanvas {
            has_selection,
            session_logging,
        } => {
            let find = keymap.tooltip_label(KeymapAction::FindInTerminal, macos);
            let find_hint = if find.is_empty() {
                Some("Ctrl+F".to_string())
            } else {
                Some(find)
            };
            vec![
                item(
                    ContextMenuActionId::TermCopy,
                    "Copy",
                    has_selection,
                    Some("Ctrl+C".into()),
                ),
                item(
                    ContextMenuActionId::TermPaste,
                    "Paste",
                    true,
                    Some("Ctrl+V".into()),
                ),
                item(
                    ContextMenuActionId::TermClearScreen,
                    "Clear Screen",
                    true,
                    None,
                ),
                item(ContextMenuActionId::TermFind, "Find", true, find_hint),
                item(
                    ContextMenuActionId::TermStartSessionLog,
                    "Start Session Logging",
                    !session_logging,
                    None,
                ),
                item(
                    ContextMenuActionId::TermStopSessionLog,
                    "Stop Session Logging",
                    session_logging,
                    None,
                ),
            ]
        }
        ContextMenuSurface::TunnelRow {
            running,
            has_address,
            ..
        } => vec![
            item(ContextMenuActionId::TunnelStart, "Start", !running, None),
            item(ContextMenuActionId::TunnelStop, "Stop", running, None),
            item(
                ContextMenuActionId::TunnelCopyAddress,
                "Copy Address",
                has_address,
                None,
            ),
            item(ContextMenuActionId::TunnelDelete, "Delete", true, None),
        ],
    }
}

fn item(
    id: ContextMenuActionId,
    label: &'static str,
    enabled: bool,
    shortcut_hint: Option<String>,
) -> ContextMenuItem {
    ContextMenuItem {
        id,
        label,
        enabled,
        shortcut_hint,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_copy_disabled_without_selection() {
        let items = items_for_surface(
            ContextMenuSurface::TerminalCanvas {
                has_selection: false,
                session_logging: false,
            },
            &KeymapRegistry::default(),
            false,
            None,
        );
        let copy = items
            .iter()
            .find(|i| i.id == ContextMenuActionId::TermCopy)
            .unwrap();
        assert!(!copy.enabled);
        let paste = items
            .iter()
            .find(|i| i.id == ContextMenuActionId::TermPaste)
            .unwrap();
        assert!(paste.enabled);
    }

    #[test]
    fn terminal_logging_mutually_enabled() {
        let on = items_for_surface(
            ContextMenuSurface::TerminalCanvas {
                has_selection: true,
                session_logging: true,
            },
            &KeymapRegistry::default(),
            false,
            None,
        );
        assert!(
            on.iter()
                .find(|i| i.id == ContextMenuActionId::TermStopSessionLog)
                .unwrap()
                .enabled
        );
        assert!(
            !on.iter()
                .find(|i| i.id == ContextMenuActionId::TermStartSessionLog)
                .unwrap()
                .enabled
        );
    }

    #[test]
    fn tunnel_start_stop_exclusive() {
        let stopped = items_for_surface(
            ContextMenuSurface::TunnelRow {
                row_index: 0,
                running: false,
                has_address: true,
            },
            &KeymapRegistry::default(),
            false,
            None,
        );
        assert!(
            stopped
                .iter()
                .find(|i| i.id == ContextMenuActionId::TunnelStart)
                .unwrap()
                .enabled
        );
        let running = items_for_surface(
            ContextMenuSurface::TunnelRow {
                row_index: 0,
                running: true,
                has_address: true,
            },
            &KeymapRegistry::default(),
            false,
            None,
        );
        assert!(
            running
                .iter()
                .find(|i| i.id == ContextMenuActionId::TunnelStop)
                .unwrap()
                .enabled
        );
    }

    #[test]
    fn tab_header_includes_split_shortcuts() {
        let items = items_for_surface(
            ContextMenuSurface::TabHeader {
                tab_id: Uuid::new_v4(),
            },
            &KeymapRegistry::default(),
            false,
            None,
        );
        let split = items
            .iter()
            .find(|i| i.id == ContextMenuActionId::TabSplitRight)
            .unwrap();
        assert!(split.shortcut_hint.as_ref().is_some_and(|s| !s.is_empty()));
    }
}
