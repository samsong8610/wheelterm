//! Maps user intents (open profile / multiplex) to dock + bridge commands.

use wheelterm_core::ProfileId;

use crate::vm::dock_state::{DockSessionRegistry, TabId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionIntent {
    /// New SSH connection + first shell tab.
    OpenProfile { profile_id: ProfileId },
    /// Additional shell on an existing multiplexed connection.
    NewMultiplexedShell { profile_id: ProfileId },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionPlan {
    ConnectAndOpenTab {
        profile_id: ProfileId,
        tab_id: TabId,
        slot: usize,
    },
    OpenTabOnExisting {
        profile_id: ProfileId,
        tab_id: TabId,
        slot: usize,
    },
    Error {
        message: String,
    },
}

#[derive(Default)]
pub struct ConnectionFlowController {
    pub dock: DockSessionRegistry,
}

impl ConnectionFlowController {
    pub fn plan(&mut self, intent: SessionIntent, profile_name: &str) -> SessionPlan {
        match intent {
            SessionIntent::OpenProfile { profile_id } => {
                let tab_id = self.dock.open_tab(profile_id, profile_name);
                let slot = self.dock.tabs.get(&tab_id).map(|t| t.slot).unwrap_or(0);
                if self.dock.has_connection(profile_id) {
                    SessionPlan::OpenTabOnExisting {
                        profile_id,
                        tab_id,
                        slot,
                    }
                } else {
                    SessionPlan::ConnectAndOpenTab {
                        profile_id,
                        tab_id,
                        slot,
                    }
                }
            }
            SessionIntent::NewMultiplexedShell { profile_id } => {
                if !self.dock.has_connection(profile_id) {
                    return SessionPlan::Error {
                        message: "connect to host before opening multiplexed shell".into(),
                    };
                }
                let tab_id = self.dock.open_tab(profile_id, format!("{profile_name} #"));
                let slot = self.dock.tabs.get(&tab_id).unwrap().slot;
                SessionPlan::OpenTabOnExisting {
                    profile_id,
                    tab_id,
                    slot,
                }
            }
        }
    }

    pub fn on_tab_closed(&mut self, tab_id: TabId) -> Option<TabClosed> {
        let tab = self.dock.close_tab(tab_id)?;
        let connection_cleared = self.dock.clear_connection_if_unused(tab.profile_id);
        Some(TabClosed {
            profile_id: tab.profile_id,
            slot: tab.slot,
            connection_cleared,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabClosed {
    pub profile_id: ProfileId,
    pub slot: usize,
    pub connection_cleared: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn first_open_connects() {
        let pid = Uuid::new_v4();
        let mut ctrl = ConnectionFlowController::default();
        let plan = ctrl.plan(SessionIntent::OpenProfile { profile_id: pid }, "srv");
        assert!(matches!(plan, SessionPlan::ConnectAndOpenTab { .. }));
    }

    #[test]
    fn multiplex_requires_connection() {
        let pid = Uuid::new_v4();
        let mut ctrl = ConnectionFlowController::default();
        let plan = ctrl.plan(
            SessionIntent::NewMultiplexedShell { profile_id: pid },
            "srv",
        );
        assert!(matches!(plan, SessionPlan::Error { .. }));
    }
}
