//! Headless view-models for Phase 1 GUI (unit-tested without GPU).

#![allow(dead_code, unused_imports)]

mod chrome_interaction;
mod command_palette;
mod command_sender;
mod connection_flow;
mod context_menu;
mod dock_state;
mod host_key_confirm;
mod keymap_registry;
mod layout_restore;
mod lock_screen;
mod modal_focus;
mod paste_confirm;
mod profile_editor;
mod profile_modal_layout;
mod session_tree;
mod settings_modal;
mod sftp_browser;
mod sftp_panel;
mod shell_chrome;
mod shell_layout;
mod ssh_config_import;
mod status_bar;
mod sync_input;
mod tab_render_policy;
mod terminal_interaction;
mod terminal_keys;
mod theme_tokens;
mod transport_connect;
mod transport_profiles;
mod tunnel_form;
mod tunnel_panel;
mod ui_shell;
mod unified_profile_form;
mod vault_gate;
mod vault_password;

pub use chrome_interaction::{
    apply_split_ratio, flatten_for_sidebar, layout_split_handles, reset_split_at_path,
    sidebar_width_after_drag, split_at_path, split_ratio_after_drag, FlatSessionRow,
    SessionSidebarFilter, SplitHandleLayout,
};
pub use command_palette::{CommandPalette, PaletteAction};
pub use command_sender::{CommandSenderService, PreparedSend, SendTarget};
pub use connection_flow::{ConnectionFlowController, SessionIntent, SessionPlan, TabClosed};
pub use context_menu::{
    items_for_surface, ContextMenuActionId, ContextMenuItem, ContextMenuSurface,
    GroupExpansionState,
};
pub use dock_state::{
    dock_panel_active_index, tabs_at_path_are_empty, DockNode, DockSessionRegistry, SplitAxis,
    TabId, TerminalTab,
};
pub use host_key_confirm::{
    ApprovedFingerprintVerifier, HostKeyAction, HostKeyConfirmController, HostKeyModal,
};
pub use keymap_registry::{
    default_pty_shortcut_catalog, palette_action_for, pty_rule_key, GpuiModifiers, KeyChord,
    KeymapAction, KeymapExport, KeymapImportError, KeymapPresetId, KeymapRegistry, KeymapScope,
    PtyKeyDisposition, PtyShortcutSpec,
};
pub use layout_restore::{
    LayoutRestoreController, PersistedWorkspace, ReconnectPolicy, UiPreferences,
    WORKSPACE_SCHEMA_VERSION,
};
pub use lock_screen::{
    lock_overlay_keystroke_action, lock_overlay_should_focus_password, LockOverlayKeystrokeAction,
    LockScreenConfig, LockScreenController, LockUnlockOutcome,
};
pub use modal_focus::{
    modal_blocks_global_shortcuts, on_modal_enter, on_modal_escape, resolve_active_modal,
    ActiveModal, ModalEnterOutcome, ModalEscapeOutcome, ModalStackInputs, MODAL_CARD_RADIUS_PX,
    MODAL_SCRIM_OPACITY,
};
pub use paste_confirm::{PasteConfirmController, PasteConfirmView};
pub use profile_editor::{
    default_ssh_draft, MemorySecretStore, ProfileEditorService, SshAuthMethod, SshProfileDraft,
};
pub use profile_modal_layout::{
    profile_modal_total_height_px, PROFILE_MODAL_SCROLL_MAX_HEIGHT_PX, PROFILE_MODAL_WIDTH_PX,
};
pub use session_tree::{SessionTreeModel, SessionTreeNode};
pub use settings_modal::{SettingsModalState, SettingsPersistSnapshot};
pub use sftp_browser::{SftpBrowserState, SftpPanelPhase};
pub use sftp_panel::{SftpPanelModel, TransferDirection, TransferTask, TransferTaskState};
pub use shell_chrome::{
    clamp_window_size, reset_split_ratio, ActivityRailView, ChromeLayoutState, UiZoomState,
    ACTIVITY_RAIL_WIDTH_PX, DEFAULT_SPLIT_RATIO, MENU_BAR_HEIGHT_PX, PANE_MIN_HEIGHT_PX,
    PANE_MIN_WIDTH_PX, SIDEBAR_DEFAULT_WIDTH_PX, SIDEBAR_MAX_WIDTH_PX, SIDEBAR_MIN_WIDTH_PX,
    SPLIT_HANDLE_HIT_PX, TOOLBAR_BUTTON_PX, TOOLBAR_HEIGHT_PX, ZOOM_MAX, ZOOM_MIN, ZOOM_STEP,
};
pub use shell_layout::{
    main_area_fraction, MIN_MAIN_AREA_FRACTION, SIDE_RAIL_WIDTH_PX, STATUS_BAR_HEIGHT_PX,
};
pub use ssh_config_import::SshConfigImportModel;
pub use status_bar::{
    status_bar_center_metrics, status_bar_left_text, status_bar_right_segments, truncate_status_end,
};
pub use sync_input::{SyncGroupId, SyncIndicator, SyncInputRegistry};
pub use tab_render_policy::{TabRenderCoordinator, TabRenderMode};
pub use terminal_interaction::{SearchMode, TerminalInteractionState};
pub use terminal_keys::{encode_terminal_keystroke, TerminalKeystroke};
pub use theme_tokens::{
    import_theme_file, parse_color_string, AnsiPalette, ResolvedTheme, Rgb01, ThemeCatalogEntry,
    ThemeImportError, ThemeLoader, ThemeParseError, ThemeSelection, UiShellTokens, WheelTermTheme,
    WHEELTERM_DARK_ID, WHEELTERM_LIGHT_ID,
};
pub use transport_connect::{
    connect_and_open_terminal, quick_local_shell_profile, registry_with_transports,
    spawn_local_shell_session, spawn_serial_session,
};
pub use transport_profiles::{
    local_shell_draft_from_profile, serial_draft_from_profile, LocalShellProfileDraft,
    SerialProfileDraft,
};
pub use tunnel_form::TunnelFormModal;
pub use tunnel_panel::{NewTunnelDraft, TunnelKindDraft, TunnelPanelModel};
pub use ui_shell::{ShellThemeMode, UiShellConfig};
pub use unified_profile_form::{
    DeleteProfileConfirm, FieldErrors, ProfileFormIntent, ProfileProtocol,
    UnifiedProfileFormFields, UnifiedProfileFormState,
};
pub use vault_gate::{
    change_vault_password_validated, create_vault_with_validated_password, LocalVaultChoice,
    VaultGateState, VaultOperationError,
};
pub use vault_password::{validate_new_vault_password, VaultPasswordIssue, MIN_VAULT_PASSWORD_LEN};
