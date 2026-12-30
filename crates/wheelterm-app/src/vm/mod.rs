//! Headless view-models for Phase 1 GUI (unit-tested without GPU).

#![allow(dead_code, unused_imports)]

mod command_palette;
mod command_sender;
mod connection_flow;
mod dock_state;
mod host_key_confirm;
mod layout_restore;
mod lock_screen;
mod paste_confirm;
mod profile_editor;
mod session_tree;
mod sftp_panel;
mod shell_layout;
mod ssh_config_import;
mod sync_input;
mod tab_render_policy;
mod terminal_interaction;
mod transport_connect;
mod transport_profiles;
mod tunnel_panel;
mod ui_shell;
mod vault_gate;
mod vault_password;

pub use command_palette::{CommandPalette, PaletteAction};
pub use command_sender::{CommandSenderService, PreparedSend, SendTarget};
pub use connection_flow::{ConnectionFlowController, SessionIntent, SessionPlan, TabClosed};
pub use dock_state::{DockNode, DockSessionRegistry, SplitAxis, TabId, TerminalTab};
pub use host_key_confirm::{
    ApprovedFingerprintVerifier, HostKeyAction, HostKeyConfirmController, HostKeyModal,
};
pub use layout_restore::{
    LayoutRestoreController, PersistedWorkspace, ReconnectPolicy, WORKSPACE_SCHEMA_VERSION,
};
pub use lock_screen::{LockScreenConfig, LockScreenController, LockUnlockOutcome};
pub use paste_confirm::{PasteConfirmController, PasteConfirmView};
pub use profile_editor::{
    default_ssh_draft, MemorySecretStore, ProfileEditorService, SshAuthMethod, SshProfileDraft,
};
pub use session_tree::{SessionTreeModel, SessionTreeNode};
pub use sftp_panel::{SftpPanelModel, TransferDirection, TransferTask, TransferTaskState};
pub use shell_layout::{
    main_area_fraction, MIN_MAIN_AREA_FRACTION, SIDE_RAIL_WIDTH_PX, STATUS_BAR_HEIGHT_PX,
};
pub use ssh_config_import::SshConfigImportModel;
pub use sync_input::{SyncGroupId, SyncIndicator, SyncInputRegistry};
pub use tab_render_policy::{TabRenderCoordinator, TabRenderMode};
pub use terminal_interaction::{SearchMode, TerminalInteractionState};
pub use transport_connect::{connect_and_open_terminal, registry_with_transports};
pub use transport_profiles::{
    local_shell_draft_from_profile, serial_draft_from_profile, LocalShellProfileDraft,
    SerialProfileDraft,
};
pub use tunnel_panel::{NewTunnelDraft, TunnelKindDraft, TunnelPanelModel};
pub use ui_shell::{ShellThemeMode, UiShellConfig};
pub use vault_gate::{
    change_vault_password_validated, create_vault_with_validated_password, LocalVaultChoice,
    VaultGateState, VaultOperationError,
};
pub use vault_password::{validate_new_vault_password, VaultPasswordIssue, MIN_VAULT_PASSWORD_LEN};
