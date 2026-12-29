//! Headless view-models for Phase 1 GUI (unit-tested without GPU).

#![allow(dead_code, unused_imports)]

mod connection_flow;
mod dock_state;
mod host_key_confirm;
mod paste_confirm;
mod profile_editor;
mod session_tree;
mod terminal_interaction;
mod tunnel_panel;

pub use connection_flow::{ConnectionFlowController, SessionIntent, SessionPlan, TabClosed};
pub use dock_state::{DockNode, DockSessionRegistry, SplitAxis, TerminalTab};
pub use host_key_confirm::{
    ApprovedFingerprintVerifier, HostKeyAction, HostKeyConfirmController, HostKeyModal,
};
pub use paste_confirm::{PasteConfirmController, PasteConfirmView};
pub use profile_editor::{
    default_ssh_draft, MemorySecretStore, ProfileEditorService, SshAuthMethod, SshProfileDraft,
};
pub use session_tree::{SessionTreeModel, SessionTreeNode};
pub use terminal_interaction::{SearchMode, TerminalInteractionState};
pub use tunnel_panel::{NewTunnelDraft, TunnelKindDraft, TunnelPanelModel};
