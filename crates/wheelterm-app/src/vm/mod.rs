//! Headless view-models for Phase 1 GUI (unit-tested without GPU).

#![allow(dead_code, unused_imports)]

mod connection_flow;
mod dock_state;
mod host_key_confirm;
mod paste_confirm;
mod profile_editor;
mod session_tree;
mod sftp_panel;
mod ssh_config_import;
mod terminal_interaction;
mod transport_connect;
mod transport_profiles;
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
pub use sftp_panel::{SftpPanelModel, TransferDirection, TransferTask, TransferTaskState};
pub use ssh_config_import::SshConfigImportModel;
pub use terminal_interaction::{SearchMode, TerminalInteractionState};
pub use transport_connect::{connect_and_open_terminal, registry_with_transports};
pub use transport_profiles::{
    local_shell_draft_from_profile, serial_draft_from_profile, LocalShellProfileDraft,
    SerialProfileDraft,
};
pub use tunnel_panel::{NewTunnelDraft, TunnelKindDraft, TunnelPanelModel};
