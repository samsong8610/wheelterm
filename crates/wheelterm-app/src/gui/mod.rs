//! Phase 1 GPUI — profile tree, dock tabs/splits, tunnels, security modals.

mod activity_rail;
mod bridge;
mod chrome_icons;
mod command_palette_ui;
mod context_menu_ui;
mod dock_shell;
mod lock_screen_ui;
mod menu_bar;
mod modals;
mod profile_modal_ui;
mod runtime_health_ui;
mod session_sidebar;
mod settings_modal_ui;
mod sftp_panel;
mod sidebar_resize;
mod split_resize;
mod ssh_import_modal;
mod terminal_view;
mod toolbar;
mod tunnel_dock;
mod tunnel_modal_ui;
mod ui_theme;
mod vault_change_password_ui;
mod vault_setup_ui;
mod welcome_panel;
mod wheelterm_assets;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use parking_lot::RwLock;

use wheelterm_core::SessionLoggerMiddleware;
use wheelterm_storage::{ComboSecretStore, EncryptedVaultSecretStore, VaultConfig};

use bridge::{SessionBridge, UiSessionEvent};
use context_menu_ui::{render_context_menu, OpenContextMenu};
use gpui_kit::component::dock::{panel_handle, DockArea, DockLayout, DockSkin, PanelEvent};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, rgb, size, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
    Keystroke, SharedString, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use lock_screen_ui::LockScreenUi;
use modals::ModalLayer;
use profile_modal_ui::ProfileModalUi;
use session_sidebar::{SessionSidebar, SidebarAction, SidebarContextRequest};
use sidebar_resize::{sidebar_resize_handle, SidebarDragPayload};
use split_resize::{split_resize_handle, SplitDragPayload};
use terminal_view::TerminalContextRequest;
use tunnel_dock::{TunnelDockPanel, TunnelPanelAction};
use tunnel_modal_ui::TunnelModalUi;
use uuid::Uuid;
use vault_change_password_ui::VaultChangePasswordUi;
use vault_setup_ui::VaultSetupUi;
use welcome_panel::{WelcomeAction, WelcomePanel};
use wheelterm_core::{Profile, ProfileGroup, ProfileId, TransportConfig};
use wheelterm_storage::{ProfileStore, SqliteProfileStore};
use wheelterm_terminal::TerminalEngine;

use crate::logging::set_global_log_level;
use crate::operability::{
    export_diagnostics_bundle, spawn_open_logs_folder, RuntimeHealthInputs, RuntimeHealthSnapshot,
    TunnelTrafficTotals,
};
use crate::vm::{
    apply_split_ratio, change_vault_password_validated, clamp_window_size,
    create_vault_with_validated_password, default_ssh_draft, import_theme_file, items_for_surface,
    layout_split_handles, local_shell_draft_from_profile, modal_blocks_global_shortcuts,
    on_modal_enter, on_modal_escape, quick_local_shell_profile, reset_split_at_path,
    resolve_active_modal, serial_draft_from_profile, sidebar_width_after_drag, split_at_path,
    split_ratio_after_drag, status_bar_center_metrics, status_bar_left_text, truncate_status_end,
    ActiveModal, ActivityRailView, ChromeLayoutState, CommandPalette, ConnectionFlowController,
    ContextMenuActionId, ContextMenuSurface, DeleteProfileConfirm, GpuiModifiers,
    GroupExpansionState, HostKeyConfirmController, HostKeyModal, KeymapAction, KeymapPresetId,
    KeymapRegistry, LayoutRestoreController, LocalVaultChoice, LockScreenConfig,
    LockScreenController, LockUnlockOutcome, ModalEnterOutcome, ModalEscapeOutcome, PaletteAction,
    PasteConfirmView, ProfileEditorService, ProfileFormIntent, ProfileProtocol, ReconnectPolicy,
    SessionIntent, SessionPlan, SessionTreeModel, SettingsModalState, SplitAxis, SshAuthMethod,
    SshConfigImportModel, SshProfileDraft, SyncInputRegistry, TabId, TabRenderCoordinator,
    ThemeLoader, TunnelFormModal, TunnelPanelModel, UiPreferences, UiZoomState,
    UnifiedProfileFormState, VaultGateState, VaultOperationError, ACTIVITY_RAIL_WIDTH_PX,
    STATUS_BAR_HEIGHT_PX, WHEELTERM_DARK_ID, WHEELTERM_LIGHT_ID,
};
use activity_rail::ActivityRail;
use menu_bar::{InWindowMenuBar, MenuAction};
use settings_modal_ui::{SettingsModalUi, SettingsUiAction};
use sftp_panel::{SftpPanel, SftpPanelAction};
use toolbar::{MainToolbar, ToolbarAction};

pub use bridge::SessionBridge as Bridge;

pub fn run(paths: &wheelterm_core::WheeltermPaths) -> anyhow::Result<()> {
    tracing::info!("entering gui::run");
    let paths = paths.clone();
    gpui_kit::application()
        .with_assets(wheelterm_assets::WheeltermAssets::for_app())
        .run(move |cx: &mut App| {
            tracing::info!("gpui application launched, calling gpui_kit::init");
            gpui_kit::init(cx);
            let (win_w, win_h) = clamp_window_size(1280.0, 800.0, 1280.0, 800.0);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(win_w), px(win_h)), cx)),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from("WheelTerm")),
                    ..Default::default()
                }),
                focus: true,
                show: true,
                ..Default::default()
            };

            tracing::info!("requesting main window open");
            let paths_for_state = paths.clone();
            let paths_for_fatal = paths.clone();
            let open = gpui_kit::open_window(options, cx, move |window, cx| {
                tracing::info!("open_window build closure: constructing AppState");
                cx.new(|cx| AppState::new(window, cx, &paths_for_state))
            });
            cx.spawn(async move |cx| match open.await {
                Ok((handle, _view)) => {
                    tracing::info!(?handle, "main window opened successfully");
                }
                Err(err) => {
                    crate::crash::report_fatal_startup_error(
                        "Failed to open the main WheelTerm window.",
                        &paths_for_fatal,
                        Some(&err),
                    );
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
            tracing::info!("application activated, event loop running");
        });
    Ok(())
}

pub struct AppState {
    focus: FocusHandle,
    dock: Entity<DockArea>,
    bridge: Arc<SessionBridge>,
    host_key: HostKeyConfirmController,
    modals: ModalLayer,
    connection_flow: ConnectionFlowController,
    profile_service: ProfileEditorService<SqliteProfileStore, ComboSecretStore>,
    profiles: HashMap<ProfileId, Profile>,
    profile_groups: Vec<ProfileGroup>,
    sidebar: Entity<SessionSidebar>,
    tunnel_panel: Entity<TunnelDockPanel>,
    welcome: Entity<WelcomePanel>,
    profile_modal: Entity<ProfileModalUi>,
    tunnel_modal: Entity<TunnelModalUi>,
    terminals: HashMap<usize, Entity<TerminalPanel>>,
    tab_slots: HashMap<TabId, usize>,
    sync_input: Arc<Mutex<SyncInputRegistry>>,
    command_palette: CommandPalette,
    lock_screen: LockScreenController,
    vault: Option<Arc<EncryptedVaultSecretStore>>,
    vault_gate: VaultGateState,
    lock_ui: Entity<LockScreenUi>,
    vault_setup_ui: Entity<VaultSetupUi>,
    change_password_ui: Entity<VaultChangePasswordUi>,
    tab_render: TabRenderCoordinator,
    layout_restore: LayoutRestoreController,
    session_logger: Arc<SessionLoggerMiddleware>,
    active_profile: Option<ProfileId>,
    status: String,
    pending_host_connect: Option<(Profile, ProfileId, usize)>,
    profiles_bootstrap_pending: bool,
    paths: wheelterm_core::WheeltermPaths,
    health_modal_open: bool,
    disconnect_count: u64,
    tunnel_totals: TunnelTrafficTotals,
    health_notice: String,
    keymap: Arc<RwLock<KeymapRegistry>>,
    theme_loader: ThemeLoader,
    chrome: ChromeLayoutState,
    ui_zoom: UiZoomState,
    sftp_panel: Entity<SftpPanel>,
    open_menu_index: Option<usize>,
    context_menu: Option<OpenContextMenu>,
    sidebar_drag: Option<SidebarDragPayload>,
    split_drag: Option<SplitDragPayload>,
    settings_modal: Entity<SettingsModalUi>,
    tunnel_poll_frames: u32,
}

impl AppState {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        paths: &wheelterm_core::WheeltermPaths,
    ) -> Self {
        tracing::info!("AppState::new begin");
        tracing::info!(path = %paths.root.display(), "using wheelterm data directory");
        if let Err(err) = std::fs::create_dir_all(&paths.root) {
            tracing::warn!(error = %err, "could not create data directory");
        }
        let db_path = paths.profiles_db_path();
        let profile_store = SqliteProfileStore::open(&db_path)
            .unwrap_or_else(|_| SqliteProfileStore::memory_stub());

        let host_key = HostKeyConfirmController::default();
        let bridge = Arc::new(SessionBridge::new(host_key.approved_set()));
        let (area, skin) = DockSkin::dock_area("wheelterm-main", None, window, cx);
        skin.set_panel_style(gpui_kit::component::dock::PanelStyle::TabBar, cx);

        let sidebar = cx.new(|cx| SessionSidebar::new(window, cx));
        let tunnel_panel = cx.new(|cx| TunnelDockPanel::new(window, cx));
        let sftp_panel = cx.new(|cx| SftpPanel::new(window, cx));
        let profile_modal = cx.new(|cx| ProfileModalUi::new(window, cx));
        let tunnel_modal = cx.new(|cx| TunnelModalUi::new(window, cx));
        let welcome = cx.new(|cx| WelcomePanel::new(cx));

        let log_path = paths.default_session_log_path();
        let session_logger = Arc::new(SessionLoggerMiddleware::new(
            wheelterm_core::SessionLoggerOptions {
                strip_ansi: true,
                log_path,
            },
        ));
        let mut connection_flow = ConnectionFlowController::default();
        let mut layout_restore = LayoutRestoreController::default();
        let mut chrome = ChromeLayoutState::default();
        let mut ui_zoom = UiZoomState::new();
        let mut theme_loader = ThemeLoader::default();
        let mut keymap = KeymapRegistry::default();
        if let Ok(Some(restored)) = LayoutRestoreController::load_from_store(&profile_store) {
            restored.apply_layout_to(&mut connection_flow.dock);
            if let Some(snap) = &restored.snapshot {
                chrome = snap.chrome.clone();
                ui_zoom = snap.ui_zoom;
                theme_loader.selection = snap.theme_selection.clone();
                let prefs = UiPreferences {
                    theme_selection: snap.theme_selection.clone(),
                    keymap_preset: snap.keymap_preset,
                    keymap_overrides: snap.keymap_overrides.clone(),
                    pty_rules: snap.pty_rules.clone(),
                };
                prefs.apply_to_keymap(&mut keymap);
            }
            layout_restore = restored;
        }
        theme_loader.refresh_catalog(paths);
        let resolved_theme = theme_loader.active_theme(paths);
        ui_theme::apply_resolved_theme(&resolved_theme, Some(window), cx);

        let vault_path = paths.vault_path();
        let vault_gate = VaultGateState::detect(&vault_path);
        let vault = match vault_gate.choice {
            LocalVaultChoice::KeyringOnly => None,
            _ => Some(Arc::new(EncryptedVaultSecretStore::new(
                &vault_path,
                VaultConfig::default(),
            ))),
        };
        let secret_store = ComboSecretStore::new(
            wheelterm_storage::KeyringSecretStore::new("wheelterm"),
            vault.clone(),
            !vault_gate.keyring_only(),
        );
        let lock_ui = cx.new(|cx| LockScreenUi::new(window, cx));
        let vault_setup_ui = cx.new(|cx| VaultSetupUi::new(window, cx));
        let change_password_ui = cx.new(|cx| VaultChangePasswordUi::new(window, cx));
        let settings_modal = cx.new(|cx| SettingsModalUi::new(window, cx));

        let mut lock_screen = LockScreenController::new(LockScreenConfig::default());
        if vault_gate.vault_file_exists {
            if let Some(ref store) = vault {
                lock_screen.lock_manual(Some(store.as_ref()));
            }
        }
        let keyring_only = vault_gate.keyring_only();
        lock_ui.update(cx, |ui, _| ui.keyring_only = keyring_only);

        let status = if vault_gate.needs_initial_setup() {
            String::from("请初始化本地保险库主密码，或选择仅使用系统 Keyring")
        } else if vault_gate.vault_file_exists {
            String::from("请输入保险库主密码以解锁")
        } else if keyring_only {
            String::from("Ready — 仅系统 Keyring（未创建本地加密保险库）")
        } else {
            String::from("Ready")
        };

        let mut state = Self {
            focus: cx.focus_handle(),
            dock: area,
            bridge: bridge.clone(),
            host_key,
            modals: ModalLayer::default(),
            connection_flow,
            profile_service: ProfileEditorService::new(profile_store, secret_store),
            profiles: HashMap::new(),
            sidebar,
            tunnel_panel,
            welcome,
            profile_groups: Vec::new(),
            profile_modal,
            tunnel_modal,
            terminals: HashMap::new(),
            tab_slots: HashMap::new(),
            sync_input: Arc::new(Mutex::new(SyncInputRegistry::default())),
            command_palette: CommandPalette::with_defaults(),
            lock_screen,
            vault,
            vault_gate,
            lock_ui,
            vault_setup_ui,
            change_password_ui,
            tab_render: TabRenderCoordinator::default(),
            layout_restore,
            session_logger,
            active_profile: None,
            status,
            pending_host_connect: None,
            profiles_bootstrap_pending: true,
            paths: paths.clone(),
            health_modal_open: false,
            disconnect_count: 0,
            tunnel_totals: TunnelTrafficTotals::default(),
            health_notice: String::new(),
            keymap: Arc::new(RwLock::new(keymap)),
            theme_loader,
            chrome,
            ui_zoom,
            sftp_panel,
            open_menu_index: None,
            context_menu: None,
            sidebar_drag: None,
            split_drag: None,
            settings_modal,
            tunnel_poll_frames: 0,
        };
        if state
            .layout_restore
            .should_offer_reconnect(ReconnectPolicy::Always)
        {
            state.status = "Restored layout — reconnect open profiles from sidebar".into();
        }
        state.spawn_bridge(window, cx);
        state.apply_dock_layout(window, cx);
        tracing::info!("AppState::new complete (profile load deferred to first frame)");
        state
    }

    fn main_column_layout(&self, cx: &App) -> DockLayout {
        let span = 900.0_f32;
        dock_shell::main_column_from_layout(
            &self.connection_flow.dock,
            &self.terminals,
            &self.welcome,
            span,
            cx,
        )
    }

    fn main_dock_active_index(&self) -> usize {
        if self.terminals.is_empty() {
            return 0;
        }
        1 + self.terminals.len() - 1
    }

    fn apply_dock_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let main_column = self.main_column_layout(cx);
        let layout = dock_shell::workspace_shell(
            &self.chrome,
            &self.sidebar,
            &self.tunnel_panel,
            &self.sftp_panel,
            main_column,
            cx,
        );
        self.dock
            .update(cx, |dock, cx| dock.set_center(layout, window, cx));
    }

    fn poll_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let action = self.welcome.update(cx, |w, _| w.take_action());
        let Some(action) = action else {
            return;
        };
        match action {
            WelcomeAction::NewSshProfile => {
                self.open_profile_modal(ProfileProtocol::Ssh, window, cx);
            }
            WelcomeAction::NewLocalShellProfile => {
                self.open_quick_local_shell_tab(window, cx);
            }
            WelcomeAction::ImportSshConfig => {
                self.handle_palette_action(PaletteAction::ImportSshConfig, window, cx);
            }
            WelcomeAction::OpenCommandPalette => {
                self.command_palette.open = true;
                cx.notify();
            }
        }
    }

    fn spawn_bridge(&self, _window: &mut Window, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |_, cx| {
            bridge.run_event_loop(cx).await;
        })
        .detach();
    }

    fn reload_profiles(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(err) => {
                tracing::error!(error = %err, "failed to create tokio runtime for profile load");
                return;
            }
        };
        match rt.block_on(self.profile_service.load_tree_source()) {
            Ok((groups, profiles)) => {
                self.profile_groups = groups.clone();
                self.profiles = profiles.iter().map(|p| (p.id, p.clone())).collect();
                let tree = SessionTreeModel::rebuild(&groups, &profiles);
                self.sidebar.update(cx, |s, _| s.set_tree(tree));
                tracing::info!(
                    profile_count = profiles.len(),
                    group_count = groups.len(),
                    "profiles loaded from store"
                );
            }
            Err(err) => {
                tracing::error!(error = %err, "failed to load profiles from store");
            }
        }
    }

    fn on_bridge_event(&mut self, ev: UiSessionEvent, cx: &mut Context<Self>) {
        match ev {
            UiSessionEvent::Output { slot, bytes } => {
                self.session_logger.ingest_from_peer(&bytes);
                if let Some(term) = self.terminals.get(&slot) {
                    term.update(cx, |t, cx| t.apply_output(&bytes, cx));
                }
            }
            UiSessionEvent::UnknownHost {
                profile_id,
                host,
                port,
                fingerprint_sha256,
                slot,
                profile,
            } => {
                self.host_key
                    .present_unknown(&host, port, &fingerprint_sha256);
                self.modals.host_key = HostKeyModal::Unknown {
                    host,
                    port,
                    fingerprint_sha256,
                };
                self.pending_host_connect = Some((profile, profile_id, slot));
                cx.notify();
            }
            UiSessionEvent::HostKeyChanged { host, port } => {
                self.modals.host_key = HostKeyModal::KeyChanged {
                    host,
                    port,
                    line: None,
                };
                self.status = "Host key changed — connection blocked".into();
                cx.notify();
            }
            UiSessionEvent::Connected { profile_id } => {
                let is_ssh = self
                    .profiles
                    .get(&profile_id)
                    .is_some_and(|p| matches!(p.transport, TransportConfig::Ssh(_)));
                if is_ssh {
                    self.connection_flow
                        .dock
                        .register_connection(profile_id, Uuid::new_v4());
                    self.active_profile = Some(profile_id);
                    self.tunnel_panel
                        .update(cx, |p, _| p.set_profile(profile_id));
                    self.sftp_panel
                        .update(cx, |p, cx| p.set_connected(true, cx));
                    self.bridge.sftp_list_dir(profile_id, "/".into());
                    self.bridge.refresh_tunnels(profile_id);
                }
                self.status = format!("Connected {profile_id}");
                cx.notify();
            }
            UiSessionEvent::TunnelsUpdated {
                profile_id,
                snapshots,
            } => {
                self.tunnel_totals = TunnelTrafficTotals {
                    active_tunnels: snapshots.iter().filter(|s| s.active).count() as u32,
                    bytes_sent: snapshots.iter().map(|s| s.bytes_sent).sum(),
                    bytes_received: snapshots.iter().map(|s| s.bytes_received).sum(),
                };
                if self.active_profile == Some(profile_id) {
                    self.tunnel_panel
                        .update(cx, |p, _| p.sync_snapshots(&snapshots));
                }
                cx.notify();
            }
            UiSessionEvent::SftpListing {
                profile_id,
                path,
                entries,
                error,
            } => {
                if self.active_profile != Some(profile_id) {
                    return;
                }
                if let Some(err) = error {
                    self.status = format!("SFTP: {err}");
                    self.sftp_panel.update(cx, |p, cx| {
                        p.browser.status = err;
                        cx.notify();
                    });
                } else {
                    self.sftp_panel.update(cx, |p, cx| {
                        p.browser.set_listing(path.clone(), entries.clone());
                        p.model.set_listing(path, entries);
                        p.browser.status.clear();
                        cx.notify();
                    });
                    self.status = "SFTP listing updated".into();
                }
                cx.notify();
            }
            UiSessionEvent::SftpTransferProgress { task_id, progress } => {
                self.sftp_panel.update(cx, |p, cx| {
                    p.model.update_progress(task_id, progress);
                    cx.notify();
                });
            }
            UiSessionEvent::SftpTransferFinished {
                task_id,
                ok,
                message,
            } => {
                self.sftp_panel.update(cx, |p, cx| {
                    if ok {
                        p.model.mark_completed(task_id);
                    } else {
                        p.model.mark_failed(task_id);
                    }
                    p.browser.status = message.clone();
                    cx.notify();
                });
                self.status = message;
                cx.notify();
            }
            UiSessionEvent::Status { message } => {
                self.note_health_event(&message);
                self.status = message;
                cx.notify();
            }
            UiSessionEvent::Disconnected { profile_id } => {
                self.disconnect_count = self.disconnect_count.saturating_add(1);
                self.connection_flow.dock.connections.remove(&profile_id);
                if self.active_profile == Some(profile_id) {
                    self.tunnel_panel.update(cx, |p, _| p.sync_snapshots(&[]));
                }
                self.sftp_panel
                    .update(cx, |p, cx| p.set_connected(false, cx));
                self.note_health_event(format!("Disconnected {profile_id}"));
                cx.notify();
            }
            UiSessionEvent::ShellReady { .. } | UiSessionEvent::Resized { .. } => {
                cx.notify();
            }
        }
    }

    fn duplicate_profile(&mut self, id: ProfileId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut profile) = self.profiles.get(&id).cloned() else {
            return;
        };
        profile.id = Uuid::new_v4();
        profile.name = format!("{} copy", profile.name);
        let rt = tokio::runtime::Runtime::new().unwrap();
        if let Err(err) =
            rt.block_on(async { self.profile_service.profiles.save_profile(&profile).await })
        {
            self.status = format!("Duplicate failed: {err}");
        } else {
            self.status = format!("Duplicated profile {}", profile.name);
            self.reload_profiles(window, cx);
        }
        cx.notify();
    }

    fn present_context_menu(
        &mut self,
        surface: ContextMenuSurface,
        origin: (f32, f32),
        group_state: Option<GroupExpansionState>,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(OpenContextMenu {
            origin_px: origin,
            items: items_for_surface(
                surface,
                &*self.keymap.read(),
                cfg!(target_os = "macos"),
                group_state,
            ),
            surface,
        });
        cx.notify();
    }

    fn open_session_context_menu(
        &mut self,
        request: SidebarContextRequest,
        cx: &mut Context<Self>,
    ) {
        match request {
            SidebarContextRequest::Profile(profile_id, origin) => {
                self.present_context_menu(
                    ContextMenuSurface::SessionProfile { profile_id },
                    origin,
                    None,
                    cx,
                );
                return;
            }
            SidebarContextRequest::Group(group_id, origin) => {
                let collapsed = self
                    .sidebar
                    .update(cx, |s, _| s.filter_mut().is_collapsed(group_id));
                let group_state = if collapsed {
                    GroupExpansionState::Collapsed
                } else {
                    GroupExpansionState::Expanded
                };
                self.present_context_menu(
                    ContextMenuSurface::SessionGroup { group_id },
                    origin,
                    Some(group_state),
                    cx,
                );
                return;
            }
            SidebarContextRequest::Blank(origin) => {
                self.present_context_menu(ContextMenuSurface::SessionBlank, origin, None, cx);
            }
        }
    }

    fn close_tab_id(&mut self, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(closed) = self.connection_flow.on_tab_closed(tab_id) else {
            return;
        };
        self.sync_input
            .lock()
            .ok()
            .map(|mut s| s.remove_tab(tab_id));
        self.tab_slots.remove(&tab_id);
        self.terminals.remove(&closed.slot);
        self.apply_dock_layout(window, cx);
        self.persist_workspace();
        self.status = format!("Closed tab slot {}", closed.slot);
        cx.notify();
    }

    fn close_other_tabs(&mut self, keep: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let others: Vec<TabId> = self
            .connection_flow
            .dock
            .tabs
            .keys()
            .copied()
            .filter(|id| *id != keep)
            .collect();
        for tab_id in others {
            self.close_tab_id(tab_id, window, cx);
        }
    }

    fn poll_terminals(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab_ids: Vec<TabId> = self.tab_slots.keys().copied().collect();
        for tab_id in tab_ids {
            let Some(slot) = self.tab_slots.get(&tab_id).copied() else {
                continue;
            };
            let Some(term) = self.terminals.get(&slot).cloned() else {
                continue;
            };
            let (context, close, has_selection) = term.update(cx, |t, _| {
                (
                    t.take_context_request(),
                    t.close_requested,
                    t.has_selection(),
                )
            });
            if let Some(ctx) = context {
                match ctx {
                    TerminalContextRequest::TabHeader { origin } => {
                        self.present_context_menu(
                            ContextMenuSurface::TabHeader { tab_id },
                            origin,
                            None,
                            cx,
                        );
                    }
                    TerminalContextRequest::Canvas { origin } => {
                        let session_logging = self.session_logger.is_enabled();
                        self.present_context_menu(
                            ContextMenuSurface::TerminalCanvas {
                                has_selection,
                                session_logging,
                            },
                            origin,
                            None,
                            cx,
                        );
                    }
                }
            }
            if close {
                term.update(cx, |t, _| t.close_requested = false);
                self.close_tab_id(tab_id, window, cx);
            }
        }
    }

    fn poll_tunnel_context(&mut self, cx: &mut Context<Self>) {
        let Some((row_index, x, y)) = self
            .tunnel_panel
            .update(cx, |p, _| p.take_context_request())
        else {
            return;
        };
        let (running, has_address) = self.tunnel_panel.update(cx, |p, _| {
            let row = p.model.rows.get(row_index);
            (row.map(|r| r.active).unwrap_or(false), row.is_some())
        });
        self.present_context_menu(
            ContextMenuSurface::TunnelRow {
                row_index,
                running,
                has_address,
            },
            (x, y),
            None,
            cx,
        );
    }

    fn handle_context_menu_action(
        &mut self,
        action: ContextMenuActionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let surface = self.context_menu.take().map(|m| m.surface);
        match action {
            ContextMenuActionId::BlankNewSsh => {
                self.open_profile_modal(ProfileProtocol::Ssh, window, cx);
            }
            ContextMenuActionId::BlankNewSerial => {
                self.open_profile_modal(ProfileProtocol::Serial, window, cx);
            }
            ContextMenuActionId::BlankNewLocalShell => {
                self.open_quick_local_shell_tab(window, cx);
            }
            ContextMenuActionId::BlankExpandAll => {
                self.sidebar.update(cx, |s, _| s.filter_mut().expand_all());
            }
            ContextMenuActionId::BlankCollapseAll => {
                let tree = self.sidebar.update(cx, |s, _| s.tree_snapshot());
                self.sidebar
                    .update(cx, |s, _| s.filter_mut().collapse_all_groups(&tree));
            }
            ContextMenuActionId::TabSplitRight => {
                self.dispatch_keymap_action(KeymapAction::SplitHorizontal, window, cx);
            }
            ContextMenuActionId::TabSplitDown => {
                self.dispatch_keymap_action(KeymapAction::SplitVertical, window, cx);
            }
            ContextMenuActionId::TabToggleSyncInput => {
                self.dispatch_keymap_action(KeymapAction::ToggleSyncInput, window, cx);
            }
            ContextMenuActionId::TermFind => {
                self.toggle_focused_terminal_search(cx);
            }
            ContextMenuActionId::TermStartSessionLog => {
                self.handle_palette_action(PaletteAction::StartSessionLog, window, cx);
            }
            ContextMenuActionId::TermStopSessionLog => {
                self.handle_palette_action(PaletteAction::StopSessionLog, window, cx);
            }
            ContextMenuActionId::SessionConnect => {
                if let Some(ContextMenuSurface::SessionProfile { profile_id }) = surface {
                    self.open_profile(profile_id, window, cx);
                }
            }
            ContextMenuActionId::SessionEdit => {
                if let Some(ContextMenuSurface::SessionProfile { profile_id }) = surface {
                    self.open_profile_edit(profile_id, window, cx);
                }
            }
            ContextMenuActionId::SessionDuplicate => {
                if let Some(ContextMenuSurface::SessionProfile { profile_id }) = surface {
                    self.duplicate_profile(profile_id, window, cx);
                }
            }
            ContextMenuActionId::SessionDelete => {
                if let Some(ContextMenuSurface::SessionProfile { profile_id }) = surface {
                    self.prompt_delete_profile(profile_id, cx);
                }
            }
            ContextMenuActionId::GroupExpand => {
                if let Some(ContextMenuSurface::SessionGroup { group_id }) = surface {
                    self.sidebar
                        .update(cx, |s, _| s.filter_mut().expand_group(group_id));
                }
            }
            ContextMenuActionId::GroupCollapse => {
                if let Some(ContextMenuSurface::SessionGroup { group_id }) = surface {
                    self.sidebar
                        .update(cx, |s, _| s.filter_mut().collapse_group(group_id));
                }
            }
            ContextMenuActionId::GroupNewSsh => {
                if let Some(ContextMenuSurface::SessionGroup { group_id }) = surface {
                    self.open_profile_modal(ProfileProtocol::Ssh, window, cx);
                    self.status = format!("Creating SSH profile in group {group_id}");
                }
            }
            ContextMenuActionId::TabDuplicateSession => {
                if let Some(ContextMenuSurface::TabHeader { tab_id }) = surface {
                    if let Some(tab) = self.connection_flow.dock.tabs.get(&tab_id) {
                        let pid = tab.profile_id;
                        let title = tab.title.clone();
                        let plan = self
                            .connection_flow
                            .plan(SessionIntent::OpenProfile { profile_id: pid }, &title);
                        self.execute_plan(plan, pid, window, cx);
                    }
                }
            }
            ContextMenuActionId::TabClose => {
                if let Some(ContextMenuSurface::TabHeader { tab_id }) = surface {
                    self.close_tab_id(tab_id, window, cx);
                }
            }
            ContextMenuActionId::TabCloseOthers => {
                if let Some(ContextMenuSurface::TabHeader { tab_id }) = surface {
                    self.close_other_tabs(tab_id, window, cx);
                }
            }
            ContextMenuActionId::TermCopy => {
                if let Some(slot) = self.focused_slot() {
                    if let Some(term) = self.terminals.get(&slot) {
                        if term.read(cx).has_selection() {
                            self.status = "Selection captured in terminal buffer".into();
                        }
                    }
                }
            }
            ContextMenuActionId::TermPaste => {
                self.status = "Paste with Ctrl+V or bracketed paste into focused terminal".into();
            }
            ContextMenuActionId::TermClearScreen => {
                if let Some(slot) = self.focused_slot() {
                    self.bridge.write(slot, b"\x0c");
                    self.status = "Sent clear screen to terminal".into();
                }
            }
            ContextMenuActionId::TunnelStart => {
                if let (Some(profile_id), Some(ContextMenuSurface::TunnelRow { row_index, .. })) =
                    (self.active_profile, surface)
                {
                    let rule = self.tunnel_panel.update(cx, |p, _| {
                        p.model.rows.get(row_index).map(|r| r.rule.clone())
                    });
                    if let Some(rule) = rule {
                        self.bridge.open_tunnel(profile_id, rule);
                        self.status = "Starting tunnel".into();
                    }
                }
            }
            ContextMenuActionId::TunnelStop => {
                if let (Some(profile_id), Some(ContextMenuSurface::TunnelRow { row_index, .. })) =
                    (self.active_profile, surface)
                {
                    let rule = self.tunnel_panel.update(cx, |p, _| {
                        p.model.rows.get(row_index).map(|r| r.rule.clone())
                    });
                    if let Some(rule) = rule {
                        self.bridge.close_tunnel(profile_id, rule);
                        self.status = "Stopping tunnel".into();
                    }
                }
            }
            ContextMenuActionId::TunnelCopyAddress => {
                if let Some(ContextMenuSurface::TunnelRow { row_index, .. }) = surface {
                    let addr = self.tunnel_panel.update(cx, |p, _| {
                        p.model
                            .rows
                            .get(row_index)
                            .map(|r| TunnelPanelModel::tunnel_address(&r.rule))
                    });
                    if let Some(addr) = addr {
                        self.status = format!("Tunnel address: {addr}");
                    }
                }
            }
            ContextMenuActionId::TunnelDelete => {
                if let (Some(profile_id), Some(ContextMenuSurface::TunnelRow { row_index, .. })) =
                    (self.active_profile, surface)
                {
                    let rule = self.tunnel_panel.update(cx, |p, _| {
                        p.model.rows.get(row_index).map(|r| r.rule.clone())
                    });
                    if let Some(rule) = rule {
                        self.bridge.close_tunnel(profile_id, rule);
                        self.status = "Tunnel removed".into();
                    }
                }
            }
        }
        cx.notify();
    }

    fn toggle_focused_terminal_search(&mut self, cx: &mut Context<Self>) {
        let Some(slot) = self.focused_slot() else {
            return;
        };
        if let Some(term) = self.terminals.get(&slot) {
            term.update(cx, |panel, cx| panel.toggle_search_panel(cx));
        }
    }

    fn poll_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let context = self.sidebar.update(cx, |s, _| s.take_context_request());
        if let Some(context) = context {
            self.open_session_context_menu(context, cx);
        }
        let action = self.sidebar.update(cx, |s, _| s.take_action());
        if let Some(action) = action {
            match action {
                SidebarAction::DuplicateProfile(id) => self.duplicate_profile(id, window, cx),
                SidebarAction::NewProfileInGroup(gid) => {
                    self.status = format!("New SSH in group {gid} — open profile form");
                    self.open_profile_modal(ProfileProtocol::Ssh, window, cx);
                }
                SidebarAction::ExpandAllGroups => {
                    self.sidebar.update(cx, |s, _| s.filter_mut().expand_all());
                }
                SidebarAction::CollapseAllGroups => {
                    let tree = self.sidebar.update(cx, |s, _| s.tree_snapshot());
                    self.sidebar.update(cx, |s, _| {
                        s.filter_mut().collapse_all_groups(&tree);
                    });
                }
                SidebarAction::ToggleGroup(gid) => {
                    self.sidebar
                        .update(cx, |s, _| s.filter_mut().toggle_group(gid));
                }
                SidebarAction::OpenProfile(id) => self.open_profile(id, window, cx),
                SidebarAction::NewMultiplexedShell(id) => {
                    self.open_multiplex(id, window, cx);
                }
                SidebarAction::NewProfile => {
                    self.open_profile_modal(ProfileProtocol::Ssh, window, cx)
                }
                SidebarAction::NewSerialProfile => {
                    self.open_profile_modal(ProfileProtocol::Serial, window, cx);
                }
                SidebarAction::NewLocalShellProfile => {
                    self.open_profile_modal(ProfileProtocol::LocalShell, window, cx);
                }
                SidebarAction::EditProfile(id) => self.open_profile_edit(id, window, cx),
                SidebarAction::DeleteProfile(id) => self.prompt_delete_profile(id, cx),
            }
        }
    }

    fn open_quick_local_shell_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let profile = quick_local_shell_profile();
        let profile_id = profile.id;
        self.profiles.insert(profile_id, profile);
        let plan = self
            .connection_flow
            .plan(SessionIntent::OpenProfile { profile_id }, "Local Shell");
        self.execute_plan(plan, profile_id, window, cx);
        self.status = "Local shell".into();
        cx.notify();
    }

    fn open_profile(&mut self, profile_id: ProfileId, window: &mut Window, cx: &mut Context<Self>) {
        let name = self
            .profiles
            .get(&profile_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "shell".into());
        let plan = self
            .connection_flow
            .plan(SessionIntent::OpenProfile { profile_id }, &name);
        self.execute_plan(plan, profile_id, window, cx);
    }

    fn open_multiplex(
        &mut self,
        profile_id: ProfileId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = self
            .profiles
            .get(&profile_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "shell".into());
        let plan = self
            .connection_flow
            .plan(SessionIntent::NewMultiplexedShell { profile_id }, &name);
        self.execute_plan(plan, profile_id, window, cx);
    }

    fn execute_plan(
        &mut self,
        plan: SessionPlan,
        profile_id: ProfileId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match plan {
            SessionPlan::ConnectAndOpenTab { slot, tab_id, .. }
            | SessionPlan::OpenTabOnExisting { slot, tab_id, .. } => {
                let profile = match self.profiles.get(&profile_id) {
                    Some(p) => p.clone(),
                    None => return,
                };
                let rt = tokio::runtime::Runtime::new().unwrap();
                let resolved = match rt.block_on(self.profile_service.resolve_for_connect(&profile))
                {
                    Ok(p) => p,
                    Err(wheelterm_core::CoreError::VaultLocked) => {
                        self.status = "保险库已锁定 — 请解锁后再连接 SSH".into();
                        cx.notify();
                        return;
                    }
                    Err(_) => profile,
                };
                let title = resolved.name.clone();
                self.open_terminal_tab(slot, title.clone(), tab_id, window, cx);
                match &resolved.transport {
                    TransportConfig::Ssh(_) => {
                        if matches!(plan, SessionPlan::ConnectAndOpenTab { .. }) {
                            self.bridge.connect_profile(resolved, profile_id, slot);
                        } else {
                            self.bridge.open_shell(profile_id, slot);
                        }
                    }
                    TransportConfig::Serial(_) | TransportConfig::LocalShell(_) => {
                        if matches!(plan, SessionPlan::ConnectAndOpenTab { .. }) {
                            self.bridge.connect_profile(resolved, profile_id, slot);
                        } else {
                            self.status =
                                "Multiplexed shells are only supported for SSH profiles".into();
                        }
                    }
                }
            }
            SessionPlan::Error { message } => {
                self.status = message;
                cx.notify();
            }
        }
    }

    fn open_terminal_tab(
        &mut self,
        slot: usize,
        title: String,
        tab_id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sync_title = title.clone();
        let term = cx.new(|cx| {
            TerminalPanel::new(
                title,
                tab_id,
                slot,
                self.bridge.clone(),
                self.keymap.clone(),
                window,
                cx,
            )
        });
        let bridge = self.bridge.clone();
        let sync = self.sync_input.clone();
        let tab_slots = Arc::new(Mutex::new(HashMap::new()));
        {
            let mut map = tab_slots.lock().expect("tab_slots");
            map.extend(self.tab_slots.clone());
            map.insert(tab_id, slot);
            self.tab_slots.insert(tab_id, slot);
        }
        term.update(cx, |panel, _| {
            let tab_slots_hook = tab_slots.clone();
            panel.set_write_hook(Arc::new(move |source_slot, data| {
                let map = tab_slots_hook.lock().expect("tab_slots lock");
                let tab_id = map
                    .iter()
                    .find_map(|(tid, s)| (*s == source_slot).then_some(*tid));
                let slots = if let Some(tid) = tab_id {
                    sync.lock()
                        .map(|s| s.broadcast_slots(tid, &map))
                        .unwrap_or_else(|_| vec![source_slot])
                } else {
                    vec![source_slot]
                };
                bridge.write_slots(&slots, data);
            }));
        });
        self.sync_input.lock().ok().map(|mut s| {
            s.add_tab_by_label(tab_id, &sync_title);
            s.focus_tab(tab_id);
        });
        self.terminals.insert(slot, term.clone());
        self.tab_render.set_active_slot(Some(slot));
        self.refresh_sync_indicators(cx);
        self.persist_workspace();
        self.apply_dock_layout(window, cx);
        term.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn runtime_health_inputs(&self) -> RuntimeHealthInputs {
        let offscreen_tabs = self
            .terminals
            .keys()
            .filter(|slot| {
                self.tab_render.mode_for_slot(**slot) == crate::vm::TabRenderMode::Offscreen
            })
            .count() as u32;
        let active_ssh_connections = self
            .connection_flow
            .dock
            .connections
            .keys()
            .filter(|id| {
                self.profiles
                    .get(id)
                    .is_some_and(|p| matches!(p.transport, TransportConfig::Ssh(_)))
            })
            .count() as u32;
        RuntimeHealthInputs {
            active_ssh_connections,
            active_terminal_channels: self.terminals.len() as u32,
            tunnel_totals: self.tunnel_totals.clone(),
            disconnect_count: self.disconnect_count,
            memory_budget: self.tab_render.budget,
            offscreen_tabs,
            last_notice: self.health_notice.clone(),
        }
    }

    fn ui_preferences(&self) -> UiPreferences {
        UiPreferences::capture_from(&self.keymap.read(), &self.theme_loader)
    }

    fn apply_theme_id(
        &mut self,
        theme_id: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.theme_loader.set_active_id(theme_id);
        self.theme_loader.refresh_catalog(&self.paths);
        let resolved = self.theme_loader.active_theme(&self.paths);
        ui_theme::apply_resolved_theme(&resolved, Some(window), cx);
        self.status = format!("Theme: {}", resolved.display_name);
        self.persist_workspace();
        cx.notify();
    }

    fn set_keymap_preset(
        &mut self,
        preset: KeymapPresetId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.keymap.write().set_preset(preset);
        self.status = format!("Keymap preset: {:?}", preset);
        self.persist_workspace();
        let _ = window;
        cx.notify();
    }

    fn export_keymap_json(&mut self) -> Result<(), String> {
        let json = self
            .keymap
            .read()
            .export_json()
            .map_err(|e| format!("export failed: {e}"))?;
        let path = self.paths.root.join("keymap-export.json");
        std::fs::write(&path, json).map_err(|e| format!("write {}: {e}", path.display()))?;
        self.status = format!("Keymap exported to {}", path.display());
        Ok(())
    }

    fn import_keymap_from_path(&mut self, path: &std::path::Path) -> Result<(), String> {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        self.keymap
            .write()
            .import_json(&raw)
            .map_err(|e| e.to_string())?;
        self.status = format!("Keymap imported from {}", path.display());
        self.persist_workspace();
        Ok(())
    }

    #[cfg(windows)]
    fn pick_import_path(title: &str) -> Option<std::path::PathBuf> {
        rfd::FileDialog::new()
            .set_title(title)
            .add_filter("JSON / TOML", &["json", "toml"])
            .pick_file()
    }

    fn import_custom_theme_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(windows)]
        {
            if let Some(path) = Self::pick_import_path("Import custom theme") {
                match import_theme_file(&path, &self.paths.themes_dir()) {
                    Ok(id) => {
                        self.apply_theme_id(id, window, cx);
                    }
                    Err(err) => {
                        self.status = format!("Theme import failed: {err}");
                        cx.notify();
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (window,);
            let themes = self.paths.themes_dir();
            let _ = std::fs::create_dir_all(&themes);
            self.status = format!(
                "Copy a .json/.toml theme into {} and pick it from the View menu",
                themes.display()
            );
            cx.notify();
        }
    }

    fn import_keymap_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(windows)]
        {
            if let Some(path) = Self::pick_import_path("Import keymap JSON") {
                match self.import_keymap_from_path(&path) {
                    Ok(()) => {}
                    Err(err) => self.status = err,
                }
                let _ = window;
                cx.notify();
            }
        }
        #[cfg(not(windows))]
        {
            let _ = window;
            let path = self.paths.root.join("keymap-import.json");
            if path.is_file() {
                match self.import_keymap_from_path(&path) {
                    Ok(()) => {}
                    Err(err) => self.status = err,
                }
            } else {
                self.status = format!(
                    "Place keymap JSON at {} then run Import Keymap again",
                    path.display()
                );
            }
            cx.notify();
        }
    }

    fn open_themes_folder(&mut self, cx: &mut Context<Self>) {
        let dir = self.paths.themes_dir();
        let _ = std::fs::create_dir_all(&dir);
        let handle = spawn_open_logs_folder(dir);
        cx.spawn(async move |this, cx| {
            let ok = handle.join().unwrap_or(false);
            if !ok {
                let _ = this.update(cx, |state, cx| {
                    state.status = "Could not open themes folder in file manager".into();
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn modal_stack_inputs(&self, cx: &App) -> crate::vm::ModalStackInputs {
        let change_password_open = self.change_password_ui.read(cx).open;
        let profile_modal_ui = self.profile_modal.read(cx);
        ui_theme::modal_stack_inputs_from_app(
            self.vault_gate.vault_setup_visible(),
            self.lock_screen.is_locked() || self.vault_startup_unlock_pending(),
            self.vault_startup_unlock_pending(),
            change_password_open,
            !matches!(self.modals.host_key, HostKeyModal::None),
            matches!(self.modals.paste, PasteConfirmView::Pending { .. }),
            self.command_palette.open,
            self.health_modal_open,
            profile_modal_ui.form.as_ref().is_some_and(|f| f.visible),
            profile_modal_ui
                .delete_confirm
                .as_ref()
                .is_some_and(|d| d.visible),
            self.tunnel_modal
                .read(cx)
                .modal
                .as_ref()
                .is_some_and(|m| m.visible),
            self.settings_modal
                .read(cx)
                .modal
                .as_ref()
                .is_some_and(|m| m.open),
        )
    }

    fn open_settings_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = SettingsModalState::open_from_app(
            &self.theme_loader.selection,
            &self.keymap.read(),
            self.ui_zoom,
        );
        self.settings_modal.update(cx, |ui, cx| {
            ui.open(state, cx);
        });
        let _ = window;
        cx.notify();
    }

    fn apply_settings_from_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.settings_modal.read(cx).modal.clone() else {
            return;
        };
        modal.apply_to_keymap(&mut self.keymap.write());
        self.theme_loader.selection = modal.theme_selection.clone();
        self.ui_zoom = modal.zoom;
        let resolved = self.theme_loader.active_theme(&self.paths);
        ui_theme::apply_resolved_theme(&resolved, Some(window), cx);
        self.persist_workspace();
        self.settings_modal.update(cx, |ui, cx| {
            ui.modal = None;
            cx.notify();
        });
        self.status = "Settings applied".into();
        cx.notify();
    }

    fn poll_settings_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (apply, cancel, pending) = self.settings_modal.update(cx, |ui, cx| {
            if let Some(action) = ui.take_pending() {
                match action {
                    SettingsUiAction::ZoomIn => {
                        if let Some(m) = ui.modal.as_mut() {
                            m.zoom_in();
                        }
                    }
                    SettingsUiAction::ZoomOut => {
                        if let Some(m) = ui.modal.as_mut() {
                            m.zoom_out();
                        }
                    }
                    SettingsUiAction::ZoomReset => {
                        if let Some(m) = ui.modal.as_mut() {
                            m.zoom_reset();
                        }
                    }
                    other => {
                        ui.pending = Some(other);
                    }
                }
                cx.notify();
            }
            let pending = ui.take_pending();
            (ui.apply_pending, ui.cancel_pending, pending)
        });
        if let Some(action) = pending {
            match action {
                SettingsUiAction::ImportTheme => self.import_custom_theme_dialog(window, cx),
                SettingsUiAction::OpenThemesFolder => {
                    let themes = self.paths.themes_dir();
                    let _ = std::fs::create_dir_all(&themes);
                    self.status = format!("Themes folder: {}", themes.display());
                    cx.notify();
                }
                SettingsUiAction::ExportKeymap => {
                    if let Err(err) = self.export_keymap_json() {
                        self.status = err;
                        cx.notify();
                    }
                }
                SettingsUiAction::ImportKeymap => self.import_keymap_dialog(window, cx),
                _ => {}
            }
        }
        if cancel {
            self.settings_modal.update(cx, |ui, cx| {
                ui.modal = None;
                ui.cancel_pending = false;
                cx.notify();
            });
        }
        if apply {
            self.settings_modal
                .update(cx, |ui, _| ui.apply_pending = false);
            self.apply_settings_from_modal(window, cx);
        }
    }

    fn runtime_health_snapshot(&self) -> RuntimeHealthSnapshot {
        RuntimeHealthSnapshot::capture(&self.paths, &self.runtime_health_inputs())
    }

    fn note_health_event(&mut self, message: impl Into<String>) {
        self.health_notice = message.into();
    }

    fn refresh_sync_indicators(&self, cx: &mut Context<Self>) {
        let indicator = self
            .sync_input
            .lock()
            .map(|s| s.indicator_for_focused())
            .unwrap_or(crate::vm::SyncIndicator {
                active: false,
                member_count: 0,
            });
        for term in self.terminals.values() {
            term.update(cx, |t, cx| {
                t.sync_indicator_active = indicator.active;
                cx.notify();
            });
        }
    }

    fn handle_palette_action(
        &mut self,
        action: PaletteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            PaletteAction::SplitHorizontal => self.split_dock(SplitAxis::Horizontal, window, cx),
            PaletteAction::SplitVertical => self.split_dock(SplitAxis::Vertical, window, cx),
            PaletteAction::ToggleSyncInput => {
                let _ = self
                    .sync_input
                    .lock()
                    .map(|mut s| s.toggle_sync_for_focused());
                self.refresh_sync_indicators(cx);
            }
            PaletteAction::DisableSyncInput => {
                if self
                    .sync_input
                    .lock()
                    .map(|mut s| s.disable_sync_for_focused())
                    .unwrap_or(false)
                {
                    self.refresh_sync_indicators(cx);
                }
            }
            PaletteAction::LockScreen => {
                self.lock_ui.update(cx, |ui, _| {
                    ui.keyring_only = self.vault_gate.keyring_only();
                });
                self.lock_screen.lock_manual(self.vault.as_deref());
                if self.vault_gate.keyring_only() {
                    self.status = "已锁定（仅 Keyring 模式 — 无本地加密保险库）".into();
                }
                cx.notify();
            }
            PaletteAction::ChangeVaultPassword => {
                if self.vault_gate.keyring_only() || !self.vault_gate.vault_file_exists {
                    self.status = "未启用本地保险库，无法修改主密码".into();
                } else if self.vault.as_ref().is_none_or(|v| !v.is_unlocked()) {
                    self.status = "请先解锁保险库再修改主密码".into();
                } else {
                    self.change_password_ui.update(cx, |ui, _| ui.open_modal());
                }
                cx.notify();
            }
            PaletteAction::StartSessionLog => {
                self.session_logger.set_enabled(true);
                self.status = "Session log recording".into();
            }
            PaletteAction::StopSessionLog => {
                self.session_logger.set_enabled(false);
                self.status = "Session log stopped".into();
            }
            PaletteAction::OpenTunnels => {
                self.status = "Tunnels panel focused".into();
            }
            PaletteAction::OpenLogsFolder => {
                let dir = self.paths.logs_app_dir();
                let fallback = dir.display().to_string();
                let handle = spawn_open_logs_folder(dir);
                cx.spawn(async move |this, cx| {
                    let ok = handle.join().unwrap_or(false);
                    if !ok {
                        let _ = this.update(cx, |state, cx| {
                            state.status =
                                format!("Could not open file manager — logs: {fallback}");
                            state.note_health_event(state.status.clone());
                            cx.notify();
                        });
                    }
                })
                .detach();
                self.status = "Opening logs folder…".into();
            }
            PaletteAction::ExportDiagnosticsBundle => {
                match export_diagnostics_bundle(&self.paths) {
                    Ok(zip) => {
                        self.status = format!("Diagnostics exported: {}", zip.display());
                        self.note_health_event(format!("Exported {}", zip.display()));
                    }
                    Err(err) => {
                        self.status = format!("Diagnostics export failed: {err}");
                        self.note_health_event(format!("Export failed: {err}"));
                    }
                }
            }
            PaletteAction::ShowRuntimeHealth => {
                self.health_modal_open = true;
            }
            PaletteAction::SetLogLevelError
            | PaletteAction::SetLogLevelWarn
            | PaletteAction::SetLogLevelInfo
            | PaletteAction::SetLogLevelDebug
            | PaletteAction::SetLogLevelTrace => {
                let level = match action {
                    PaletteAction::SetLogLevelError => "error",
                    PaletteAction::SetLogLevelWarn => "warn",
                    PaletteAction::SetLogLevelInfo => "info",
                    PaletteAction::SetLogLevelDebug => "debug",
                    PaletteAction::SetLogLevelTrace => "trace",
                    _ => "info",
                };
                if set_global_log_level(level) {
                    self.status = format!("Log level set to {level}");
                } else {
                    self.status = format!("Failed to set log level {level}");
                }
            }
            PaletteAction::OpenSftp => {
                self.chrome.active_view = ActivityRailView::Sftp;
                self.chrome.sidebar_visible = true;
                self.apply_dock_layout(window, cx);
            }
            PaletteAction::ImportSshConfig => {
                let path = dirs::home_dir()
                    .map(|h| h.join(".ssh").join("config"))
                    .filter(|p| p.exists());
                match path {
                    Some(p) => match SshConfigImportModel::load_from_path(&p) {
                        Ok(model) => {
                            self.status = format!(
                                "SSH config: {} hosts, {} warnings",
                                model.entries.len(),
                                model.risk_count()
                            );
                        }
                        Err(err) => self.status = format!("SSH import failed: {err}"),
                    },
                    None => self.status = "No ~/.ssh/config found".into(),
                }
            }
            PaletteAction::NewSession => {
                self.open_profile_modal(ProfileProtocol::Ssh, window, cx);
            }
            PaletteAction::SwitchSession => {
                self.command_palette.open = true;
                self.status = "Switch session — pick a profile from the palette list".into();
            }
            PaletteAction::ThemeWheelTermDark => {
                self.apply_theme_id(WHEELTERM_DARK_ID, window, cx);
            }
            PaletteAction::ThemeWheelTermLight => {
                self.apply_theme_id(WHEELTERM_LIGHT_ID, window, cx);
            }
            PaletteAction::ImportCustomTheme => {
                self.import_custom_theme_dialog(window, cx);
            }
            PaletteAction::OpenThemesFolder => {
                self.open_themes_folder(cx);
            }
            PaletteAction::KeymapPresetWheelTermDefault => {
                self.set_keymap_preset(KeymapPresetId::WheelTermDefault, window, cx);
            }
            PaletteAction::KeymapPresetVsCode => {
                self.set_keymap_preset(KeymapPresetId::VsCode, window, cx);
            }
            PaletteAction::KeymapPresetZed => {
                self.set_keymap_preset(KeymapPresetId::Zed, window, cx);
            }
            PaletteAction::KeymapPresetVisualStudio => {
                self.set_keymap_preset(KeymapPresetId::VisualStudio, window, cx);
            }
            PaletteAction::KeymapPresetEclipse => {
                self.set_keymap_preset(KeymapPresetId::Eclipse, window, cx);
            }
            PaletteAction::ExportKeymapJson => {
                if let Err(err) = self.export_keymap_json() {
                    self.status = err;
                }
            }
            PaletteAction::ImportKeymapJson => {
                self.import_keymap_dialog(window, cx);
            }
            PaletteAction::OpenSettings => {
                self.open_settings_modal(window, cx);
            }
        }
        self.command_palette.open = false;
        cx.notify();
    }

    fn persist_workspace(&self) {
        let _ = LayoutRestoreController::persist(
            &self.profile_service.profiles,
            &self.connection_flow.dock,
            &self.chrome,
            &self.ui_zoom,
            &self.ui_preferences(),
        );
    }

    fn group_label(&self, group_id: Option<Uuid>) -> String {
        group_id
            .and_then(|gid| {
                self.profile_groups
                    .iter()
                    .find(|g| g.id == gid)
                    .map(|g| g.name.clone())
            })
            .unwrap_or_default()
    }

    fn resolve_group_id(&mut self, group_name: &str) -> Option<Uuid> {
        let name = group_name.trim();
        if name.is_empty() {
            return None;
        }
        if let Some(g) = self.profile_groups.iter().find(|g| g.name == name) {
            return Some(g.id);
        }
        let group = ProfileGroup {
            id: Uuid::new_v4(),
            name: name.to_string(),
            parent_id: None,
            default_profile_id: None,
        };
        let rt = tokio::runtime::Runtime::new().ok()?;
        if rt
            .block_on(self.profile_service.profiles.save_group(&group))
            .is_ok()
        {
            self.profile_groups.push(group.clone());
            Some(group.id)
        } else {
            None
        }
    }

    fn open_profile_modal(
        &mut self,
        protocol: ProfileProtocol,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let form = UnifiedProfileFormState::open_create(protocol);
        self.profile_modal
            .update(cx, |ui, cx| ui.open_form(form, window, cx));
        cx.notify();
    }

    fn open_profile_edit(&mut self, id: ProfileId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(profile) = self.profiles.get(&id).cloned() else {
            return;
        };
        let protocol = UnifiedProfileFormState::protocol_from_transport(&profile.transport);
        let mut form = UnifiedProfileFormState::open_edit(protocol, id);
        let group_label = self.group_label(profile.group_id);
        match &profile.transport {
            TransportConfig::Ssh(ssh) => {
                let draft = SshProfileDraft {
                    name: profile.name.clone(),
                    group_id: profile.group_id,
                    host: ssh.host.clone(),
                    port: ssh.port,
                    username: ssh.username.clone(),
                    auth_method: if ssh.use_ssh_agent {
                        SshAuthMethod::SshAgent
                    } else if ssh.private_key_path.is_some() {
                        SshAuthMethod::PrivateKey
                    } else {
                        SshAuthMethod::Password
                    },
                    private_key_path: ssh.private_key_path.clone(),
                    agent_forwarding: ssh.agent_forwarding,
                    use_ssh_agent: ssh.use_ssh_agent,
                    proxy_jump: ssh.proxy_jump.clone(),
                    ..default_ssh_draft()
                };
                form.load_from_ssh(draft, &group_label);
            }
            TransportConfig::Serial(_) => {
                if let Ok(draft) = serial_draft_from_profile(&profile) {
                    form.load_from_serial(draft, &group_label);
                }
            }
            TransportConfig::LocalShell(_) => {
                if let Ok(draft) = local_shell_draft_from_profile(&profile) {
                    form.load_from_local_shell(draft, &group_label);
                }
            }
        }
        self.profile_modal
            .update(cx, |ui, cx| ui.open_form(form, window, cx));
        cx.notify();
    }

    fn prompt_delete_profile(&mut self, id: ProfileId, cx: &mut Context<Self>) {
        let name = self
            .profiles
            .get(&id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "profile".into());
        self.profile_modal.update(cx, |ui, _| {
            ui.delete_confirm = Some(DeleteProfileConfirm::open(id, name));
            ui.form = None;
        });
        cx.notify();
    }

    fn close_profile_modals(&mut self, cx: &mut Context<Self>) {
        self.profile_modal.update(cx, |ui, _| {
            ui.form = None;
            ui.delete_confirm = None;
            ui.save_pending = false;
            ui.cancel_pending = false;
            ui.delete_confirm_pending = false;
            ui.delete_cancel_pending = false;
            ui.delete_profile_pending = false;
        });
    }

    fn poll_profile_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (save, cancel, delete_profile, del_ok, del_cancel) =
            self.profile_modal.update(cx, |ui, cx| {
                ui.sync_from_inputs(cx);
                (
                    ui.save_pending,
                    ui.cancel_pending,
                    ui.delete_profile_pending,
                    ui.delete_confirm_pending,
                    ui.delete_cancel_pending,
                )
            });
        if delete_profile {
            self.profile_modal.update(cx, |ui, _| {
                ui.delete_profile_pending = false;
            });
            if let Some(form) = self.profile_modal.read(cx).form.as_ref() {
                if let ProfileFormIntent::Edit(id) = form.intent {
                    self.prompt_delete_profile(id, cx);
                }
            }
            cx.notify();
            return;
        }
        if cancel || del_cancel {
            self.close_profile_modals(cx);
            cx.notify();
            return;
        }
        if del_ok {
            if let Some(del) = self
                .profile_modal
                .read(cx)
                .delete_confirm
                .as_ref()
                .map(|d| d.profile_id)
            {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let _ = rt.block_on(self.profile_service.delete_profile(del));
                self.close_profile_modals(cx);
                self.reload_profiles(window, cx);
                self.status = "Profile deleted".into();
            }
            cx.notify();
            return;
        }
        if !save {
            return;
        }
        self.profile_modal
            .update(cx, |ui, _| ui.save_pending = false);
        let mut form = match self.profile_modal.read(cx).form.clone() {
            Some(f) => f,
            None => return,
        };
        if !form.validate() {
            self.profile_modal.update(cx, |ui, cx| {
                ui.form = Some(form);
                cx.notify();
            });
            return;
        }
        let group_id = self.resolve_group_id(&form.fields.group_name);
        let rt = tokio::runtime::Runtime::new().unwrap();
        let existing = match form.intent {
            ProfileFormIntent::Edit(id) => Some(id),
            ProfileFormIntent::Create { .. } => None,
        };
        let result = match form.fields.protocol {
            ProfileProtocol::Ssh => form.to_ssh_draft(group_id).and_then(|draft| {
                rt.block_on(self.profile_service.save_ssh_profile(existing, &draft))
            }),
            ProfileProtocol::Serial => form.to_serial_draft(group_id).and_then(|draft| {
                rt.block_on(self.profile_service.save_serial_profile(existing, &draft))
            }),
            ProfileProtocol::LocalShell => form.to_local_shell_draft(group_id).and_then(|draft| {
                rt.block_on(
                    self.profile_service
                        .save_local_shell_profile(existing, &draft),
                )
            }),
        };
        match result {
            Ok(profile) => {
                self.profiles.insert(profile.id, profile);
                self.close_profile_modals(cx);
                self.reload_profiles(window, cx);
                self.status = "Profile saved".into();
            }
            Err(err) => {
                form.errors.general = Some(err.to_string());
                self.profile_modal.update(cx, |ui, cx| {
                    ui.form = Some(form);
                    cx.notify();
                });
            }
        }
        cx.notify();
    }

    fn open_tunnel_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tunnel_modal.update(cx, |ui, cx| {
            ui.open(TunnelFormModal::open(), window, cx);
        });
        cx.notify();
    }

    fn sftp_list_active(&mut self, path: String) {
        let Some(profile_id) = self.active_profile else {
            self.status = "Connect an SSH session first".into();
            return;
        };
        self.bridge.sftp_list_dir(profile_id, path);
    }

    #[cfg(windows)]
    fn pick_path_for_transfer(title: &str, save: bool) -> Option<std::path::PathBuf> {
        if save {
            rfd::FileDialog::new().set_title(title).save_file()
        } else {
            rfd::FileDialog::new().set_title(title).pick_file()
        }
    }

    fn poll_sftp_panel(&mut self, cx: &mut Context<Self>) {
        let action = self.sftp_panel.update(cx, |p, cx| p.take_action());
        let Some(action) = action else {
            return;
        };
        match action {
            SftpPanelAction::NavigateUp => {
                let cwd = self.sftp_panel.update(cx, |p, cx| {
                    if p.browser.navigate_up() {
                        p.model.cwd = p.browser.cwd.clone();
                    }
                    let path = p.browser.cwd.clone();
                    cx.notify();
                    path
                });
                self.sftp_list_active(cwd);
            }
            SftpPanelAction::Refresh => {
                let cwd = self.sftp_panel.read(cx).browser.cwd.clone();
                self.sftp_list_active(cwd);
            }
            SftpPanelAction::OpenPath(path) => {
                self.sftp_list_active(path);
            }
            SftpPanelAction::UploadRequested => {
                let Some(profile_id) = self.active_profile else {
                    self.status = "Connect an SSH session first".into();
                    cx.notify();
                    return;
                };
                let cwd = self.sftp_panel.read(cx).browser.cwd.clone();
                #[cfg(windows)]
                let local = Self::pick_path_for_transfer("Upload file", false);
                #[cfg(not(windows))]
                let local: Option<std::path::PathBuf> = {
                    let fallback = self.paths.root.join("sftp-upload.bin");
                    fallback.is_file().then_some(fallback)
                };
                let Some(local) = local else {
                    self.status = "Upload cancelled".into();
                    cx.notify();
                    return;
                };
                let remote = format!(
                    "{}/{}",
                    cwd.trim_end_matches('/'),
                    local
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("upload.bin")
                );
                let (task_id, cancel) = self.sftp_panel.update(cx, |p, cx| {
                    let id = p.model.queue_upload(local.clone(), remote.clone());
                    let cancel = p.model.tasks.last().map(|t| t.cancel.clone()).unwrap();
                    cx.notify();
                    (id, cancel)
                });
                self.bridge
                    .sftp_upload(profile_id, task_id, local, remote, cancel);
                self.status = "SFTP upload started".into();
            }
            SftpPanelAction::DownloadRequested(path) => {
                let Some(profile_id) = self.active_profile else {
                    self.status = "Connect an SSH session first".into();
                    cx.notify();
                    return;
                };
                let file_name = std::path::Path::new(&path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("download.bin");
                #[cfg(windows)]
                let local = Self::pick_path_for_transfer("Save download as", true);
                #[cfg(not(windows))]
                let local = Some(self.paths.root.join(file_name));
                let Some(local) = local else {
                    self.status = "Download cancelled".into();
                    cx.notify();
                    return;
                };
                let (task_id, cancel) = self.sftp_panel.update(cx, |p, cx| {
                    let id = p.model.queue_download(path.clone(), local.clone());
                    let cancel = p.model.tasks.last().map(|t| t.cancel.clone()).unwrap();
                    cx.notify();
                    (id, cancel)
                });
                self.bridge
                    .sftp_download(profile_id, task_id, path, local, cancel);
                self.status = "SFTP download started".into();
            }
        }
        cx.notify();
    }

    fn poll_tunnel_modal(&mut self, cx: &mut Context<Self>) {
        let (save, cancel) = self.tunnel_modal.update(cx, |ui, cx| {
            ui.sync_from_inputs(cx);
            (ui.save_pending, ui.cancel_pending)
        });
        if cancel {
            self.tunnel_modal.update(cx, |ui, _| {
                ui.modal = None;
                ui.cancel_pending = false;
            });
            cx.notify();
            return;
        }
        if !save {
            return;
        }
        self.tunnel_modal
            .update(cx, |ui, _| ui.save_pending = false);
        let Some(mut modal) = self.tunnel_modal.read(cx).modal.clone() else {
            return;
        };
        if !modal.validate() {
            self.tunnel_modal.update(cx, |ui, cx| {
                ui.modal = Some(modal);
                cx.notify();
            });
            return;
        }
        let Some(profile_id) = self.active_profile else {
            modal.errors.general = Some("Connect an SSH session first".into());
            self.tunnel_modal.update(cx, |ui, cx| {
                ui.modal = Some(modal);
                cx.notify();
            });
            return;
        };
        match modal.to_draft() {
            Ok(draft) => {
                if let Ok(rule) = draft.validate_and_build() {
                    self.bridge.open_tunnel(profile_id, rule);
                    self.status = "Tunnel starting".into();
                }
                self.tunnel_modal.update(cx, |ui, _| ui.modal = None);
            }
            Err(err) => {
                modal.errors.general = Some(err.to_string());
                self.tunnel_modal.update(cx, |ui, cx| {
                    ui.modal = Some(modal);
                    cx.notify();
                });
            }
        }
        cx.notify();
    }

    fn poll_tunnel_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let action = self.tunnel_panel.update(cx, |p, _| p.take_action());
        if let Some(TunnelPanelAction::ShowCreateModal) = action {
            self.open_tunnel_modal(window, cx);
            return;
        }
        let Some(profile_id) = self.active_profile else {
            return;
        };
        if let Some(action) = action {
            match action {
                TunnelPanelAction::ShowCreateModal => {}
                TunnelPanelAction::Refresh => self.bridge.refresh_tunnels(profile_id),
                TunnelPanelAction::Open(draft) => {
                    if let Ok(rule) = draft.validate_and_build() {
                        self.bridge.open_tunnel(profile_id, rule);
                    }
                }
                TunnelPanelAction::Close(rule) => {
                    self.bridge.close_tunnel(profile_id, rule);
                }
            }
        }
    }

    fn split_dock(&mut self, axis: SplitAxis, _window: &mut Window, cx: &mut Context<Self>) {
        use crate::vm::DockSessionRegistry;
        let current = std::mem::take(&mut self.connection_flow.dock.layout);
        self.connection_flow.dock.layout = DockSessionRegistry::split_active(axis, current);
        self.persist_workspace();
        cx.notify();
    }

    fn focused_slot(&self) -> Option<usize> {
        self.sync_input
            .lock()
            .ok()
            .and_then(|s| s.focused_tab())
            .and_then(|tab| self.tab_slots.get(&tab).copied())
    }

    fn apply_tab_render_policies(&mut self, cx: &mut Context<Self>) {
        let active = self.focused_slot();
        self.tab_render.set_active_slot(active);
        for (&slot, term) in &self.terminals {
            let cap = self.tab_render.scrollback_cap_for_slot(slot);
            let mode = self.tab_render.mode_for_slot(slot);
            term.update(cx, |panel, _| panel.set_render_mode(mode, cap));
        }
    }

    fn dispatch_keymap_action(
        &mut self,
        action: KeymapAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            KeymapAction::CommandPalette => {
                self.command_palette.toggle();
            }
            KeymapAction::SplitHorizontal => self.split_dock(SplitAxis::Horizontal, window, cx),
            KeymapAction::SplitVertical => self.split_dock(SplitAxis::Vertical, window, cx),
            KeymapAction::ToggleSyncInput => {
                let _ = self
                    .sync_input
                    .lock()
                    .map(|mut s| s.toggle_sync_for_focused());
                self.refresh_sync_indicators(cx);
            }
            KeymapAction::DisableSyncInput => {
                if self
                    .sync_input
                    .lock()
                    .map(|mut s| s.disable_sync_for_focused())
                    .unwrap_or(false)
                {
                    self.refresh_sync_indicators(cx);
                }
            }
            KeymapAction::ToggleSidebar => {
                self.chrome.sidebar_visible = !self.chrome.sidebar_visible;
                self.apply_dock_layout(window, cx);
            }
            KeymapAction::LockScreen => {
                self.handle_palette_action(PaletteAction::LockScreen, window, cx);
                return;
            }
            KeymapAction::ZoomIn => self.ui_zoom.zoom_in(),
            KeymapAction::ZoomOut => self.ui_zoom.zoom_out(),
            KeymapAction::ZoomReset => self.ui_zoom.reset(),
            KeymapAction::ImportSshConfig => {
                self.handle_palette_action(PaletteAction::ImportSshConfig, window, cx);
                return;
            }
            KeymapAction::OpenDiagnostics => {
                self.handle_palette_action(PaletteAction::ExportDiagnosticsBundle, window, cx);
                return;
            }
            KeymapAction::OpenLogs => {
                self.handle_palette_action(PaletteAction::OpenLogsFolder, window, cx);
                return;
            }
            KeymapAction::NewSshSession => {
                self.open_profile_modal(ProfileProtocol::Ssh, window, cx);
            }
            KeymapAction::NewLocalShell => {
                self.open_quick_local_shell_tab(window, cx);
            }
            KeymapAction::OpenSettings => {
                self.open_settings_modal(window, cx);
            }
            KeymapAction::FindInTerminal => {
                self.toggle_focused_terminal_search(cx);
            }
        }
        self.persist_workspace();
        cx.notify();
    }

    fn handle_menu_action(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_menu_index = None;
        match action {
            MenuAction::CommandPalette => {
                self.dispatch_keymap_action(KeymapAction::CommandPalette, window, cx)
            }
            MenuAction::NewSshProfile => {
                self.dispatch_keymap_action(KeymapAction::NewSshSession, window, cx)
            }
            MenuAction::NewLocalShell => {
                self.dispatch_keymap_action(KeymapAction::NewLocalShell, window, cx)
            }
            MenuAction::ImportSshConfig => {
                self.dispatch_keymap_action(KeymapAction::ImportSshConfig, window, cx)
            }
            MenuAction::SplitHorizontal => {
                self.dispatch_keymap_action(KeymapAction::SplitHorizontal, window, cx)
            }
            MenuAction::SplitVertical => {
                self.dispatch_keymap_action(KeymapAction::SplitVertical, window, cx)
            }
            MenuAction::ToggleSidebar => {
                self.dispatch_keymap_action(KeymapAction::ToggleSidebar, window, cx)
            }
            MenuAction::ToggleSyncInput => {
                self.dispatch_keymap_action(KeymapAction::ToggleSyncInput, window, cx)
            }
            MenuAction::LockScreen => {
                self.dispatch_keymap_action(KeymapAction::LockScreen, window, cx)
            }
            MenuAction::OpenLogs => self.dispatch_keymap_action(KeymapAction::OpenLogs, window, cx),
            MenuAction::ExportDiagnostics => {
                self.dispatch_keymap_action(KeymapAction::OpenDiagnostics, window, cx)
            }
            MenuAction::ShowRuntimeHealth => {
                self.handle_palette_action(PaletteAction::ShowRuntimeHealth, window, cx);
            }
            MenuAction::ZoomIn => self.dispatch_keymap_action(KeymapAction::ZoomIn, window, cx),
            MenuAction::ZoomOut => self.dispatch_keymap_action(KeymapAction::ZoomOut, window, cx),
            MenuAction::ZoomReset => {
                self.dispatch_keymap_action(KeymapAction::ZoomReset, window, cx)
            }
            MenuAction::NewSerialProfile => {
                self.open_profile_modal(ProfileProtocol::Serial, window, cx);
            }
            MenuAction::FindInTerminal => {
                self.dispatch_keymap_action(KeymapAction::FindInTerminal, window, cx);
            }
            MenuAction::OpenSettings => {
                self.open_settings_modal(window, cx);
            }
            MenuAction::Copy => {
                if let Some(slot) = self.focused_slot() {
                    if let Some(term) = self.terminals.get(&slot) {
                        let _ = term.read(cx).has_selection();
                        self.status = "Copy selection from focused terminal".into();
                    }
                }
            }
            MenuAction::Paste => {
                self.status = "Paste into focused terminal (Ctrl+V / bracketed paste)".into();
            }
            MenuAction::ThemeWheelTermDark => {
                self.apply_theme_id(WHEELTERM_DARK_ID, window, cx);
            }
            MenuAction::ThemeWheelTermLight => {
                self.apply_theme_id(WHEELTERM_LIGHT_ID, window, cx);
            }
            MenuAction::ImportCustomTheme => {
                self.import_custom_theme_dialog(window, cx);
            }
            MenuAction::OpenThemesFolder => {
                self.open_themes_folder(cx);
            }
            MenuAction::KeymapWheelTermDefault => {
                self.set_keymap_preset(KeymapPresetId::WheelTermDefault, window, cx);
            }
            MenuAction::KeymapVsCode => {
                self.set_keymap_preset(KeymapPresetId::VsCode, window, cx);
            }
            MenuAction::KeymapZed => {
                self.set_keymap_preset(KeymapPresetId::Zed, window, cx);
            }
            MenuAction::KeymapVisualStudio => {
                self.set_keymap_preset(KeymapPresetId::VisualStudio, window, cx);
            }
            MenuAction::KeymapEclipse => {
                self.set_keymap_preset(KeymapPresetId::Eclipse, window, cx);
            }
            MenuAction::ExportKeymapJson => {
                if let Err(err) = self.export_keymap_json() {
                    self.status = err;
                }
                cx.notify();
            }
            MenuAction::ImportKeymapJson => {
                self.import_keymap_dialog(window, cx);
            }
            MenuAction::SwitchCustomTheme(idx) => {
                if let Some(id) = self
                    .theme_loader
                    .catalog()
                    .iter()
                    .filter(|e| !e.builtin)
                    .nth(idx)
                    .map(|e| e.id.clone())
                {
                    self.apply_theme_id(id, window, cx);
                }
            }
            MenuAction::CloseTab => {
                if let Some(slot) = self.focused_slot() {
                    if let Some(term) = self.terminals.get(&slot) {
                        term.update(cx, |t, cx| {
                            t.close_requested = true;
                            cx.notify();
                        });
                    }
                }
            }
            MenuAction::StartSessionLog => {
                self.handle_palette_action(PaletteAction::StartSessionLog, window, cx);
            }
            MenuAction::StopSessionLog => {
                self.handle_palette_action(PaletteAction::StopSessionLog, window, cx);
            }
            MenuAction::OpenTunnels => {
                self.chrome.active_view = ActivityRailView::Tunnels;
                self.chrome.sidebar_visible = true;
                self.apply_dock_layout(window, cx);
            }
            MenuAction::OpenSftp => {
                self.handle_palette_action(PaletteAction::OpenSftp, window, cx);
            }
        }
    }

    fn handle_toolbar_action(
        &mut self,
        action: ToolbarAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            ToolbarAction::NewSsh => {
                self.dispatch_keymap_action(KeymapAction::NewSshSession, window, cx)
            }
            ToolbarAction::NewLocalShell => {
                self.dispatch_keymap_action(KeymapAction::NewLocalShell, window, cx)
            }
            ToolbarAction::ImportSshConfig => {
                self.dispatch_keymap_action(KeymapAction::ImportSshConfig, window, cx)
            }
            ToolbarAction::SplitHorizontal => {
                self.dispatch_keymap_action(KeymapAction::SplitHorizontal, window, cx)
            }
            ToolbarAction::SplitVertical => {
                self.dispatch_keymap_action(KeymapAction::SplitVertical, window, cx)
            }
            ToolbarAction::ToggleSyncInput => {
                self.dispatch_keymap_action(KeymapAction::ToggleSyncInput, window, cx)
            }
            ToolbarAction::ToggleSidebar => {
                self.dispatch_keymap_action(KeymapAction::ToggleSidebar, window, cx)
            }
            ToolbarAction::CommandPalette => {
                self.dispatch_keymap_action(KeymapAction::CommandPalette, window, cx)
            }
            ToolbarAction::LockScreen => {
                self.dispatch_keymap_action(KeymapAction::LockScreen, window, cx)
            }
            ToolbarAction::ShowRuntimeHealth => {
                self.handle_palette_action(PaletteAction::ShowRuntimeHealth, window, cx);
            }
            ToolbarAction::OpenLogs => {
                self.dispatch_keymap_action(KeymapAction::OpenLogs, window, cx)
            }
            ToolbarAction::ExportDiagnostics => {
                self.dispatch_keymap_action(KeymapAction::OpenDiagnostics, window, cx)
            }
        }
    }

    fn select_activity_view(
        &mut self,
        view: ActivityRailView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chrome.select_rail_view(view);
        self.apply_dock_layout(window, cx);
        self.persist_workspace();
        cx.notify();
    }

    fn sync_active_for_toolbar(&self) -> bool {
        self.sync_input
            .lock()
            .map(|s| s.indicator_for_focused().active)
            .unwrap_or(false)
    }

    fn dismiss_active_modal(&mut self, active: ActiveModal, cx: &mut Context<Self>) {
        match active {
            ActiveModal::RuntimeHealth => self.health_modal_open = false,
            ActiveModal::CommandPalette => {
                self.command_palette.open = false;
                self.command_palette.query.clear();
                self.command_palette.selected = 0;
            }
            ActiveModal::HostKey => self.modals.host_key = HostKeyModal::None,
            ActiveModal::PasteConfirm => self.modals.paste = PasteConfirmView::Hidden,
            ActiveModal::ChangeVaultPassword => {
                self.change_password_ui.update(cx, |ui, _| ui.close_modal());
            }
            ActiveModal::ProfileForm | ActiveModal::TunnelForm => {
                self.close_profile_modals(cx);
                self.tunnel_modal.update(cx, |ui, _| ui.modal = None);
            }
            ActiveModal::Settings => {
                self.settings_modal.update(cx, |ui, cx| {
                    ui.modal = None;
                    cx.notify();
                });
            }
            ActiveModal::DeleteProfileConfirm => self.close_profile_modals(cx),
            ActiveModal::VaultSetup | ActiveModal::LockScreen | ActiveModal::None => {}
        }
        cx.notify();
    }

    fn confirm_active_modal(
        &mut self,
        active: ActiveModal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match active {
            ActiveModal::CommandPalette => {
                if let Some(action) = self.command_palette.selected_action() {
                    self.handle_palette_action(action, window, cx);
                }
            }
            ActiveModal::RuntimeHealth => self.health_modal_open = false,
            ActiveModal::PasteConfirm => self.modals.paste_confirm_pending = true,
            ActiveModal::HostKey => self.modals.host_approve_pending = true,
            ActiveModal::ChangeVaultPassword => {
                self.change_password_ui.update(cx, |ui, _| {
                    ui.submit_pending = true;
                });
            }
            ActiveModal::LockScreen => self.attempt_unlock(window, cx),
            ActiveModal::ProfileForm => {
                self.profile_modal
                    .update(cx, |ui, _| ui.save_pending = true);
                self.poll_profile_modal(window, cx);
            }
            ActiveModal::DeleteProfileConfirm => {
                self.profile_modal
                    .update(cx, |ui, _| ui.delete_confirm_pending = true);
                self.poll_profile_modal(window, cx);
            }
            ActiveModal::TunnelForm => {
                self.tunnel_modal.update(cx, |ui, _| ui.save_pending = true);
                self.poll_tunnel_modal(cx);
            }
            ActiveModal::Settings => {
                self.settings_modal
                    .update(cx, |ui, _| ui.apply_pending = true);
                self.poll_settings_modal(window, cx);
            }
            ActiveModal::VaultSetup | ActiveModal::None => {}
        }
        cx.notify();
    }

    fn handle_global_keystroke(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vault_gate.needs_initial_setup() {
            return;
        }
        if self.lock_screen.is_locked() || self.vault_startup_unlock_pending() {
            if keystroke.key == "enter" || keystroke.key == "escape" {
                if keystroke.key == "enter" {
                    self.attempt_unlock(window, cx);
                }
                return;
            }
            if keystroke.key == "backspace" {
                return;
            }
            if let Some(ch) = &keystroke.key_char {
                let typed = ch.clone();
                self.lock_ui.update(cx, |ui, cx| {
                    let current = ui.password_input.read(cx).value().to_string();
                    ui.password_input.update(cx, |input, cx| {
                        input.set_value(format!("{current}{typed}"), window, cx);
                    });
                });
            }
            return;
        }

        let stack = self.modal_stack_inputs(cx);
        let active_modal = resolve_active_modal(stack);
        if active_modal != ActiveModal::None {
            if keystroke.key == "escape" {
                match on_modal_escape(active_modal, self.vault_startup_unlock_pending()) {
                    ModalEscapeOutcome::Dismiss => self.dismiss_active_modal(active_modal, cx),
                    ModalEscapeOutcome::Blocked | ModalEscapeOutcome::NoOp => {}
                }
                return;
            }
            if keystroke.key == "enter"
                && on_modal_enter(active_modal) == ModalEnterOutcome::ConfirmPrimary
            {
                self.confirm_active_modal(active_modal, window, cx);
                return;
            }
            if modal_blocks_global_shortcuts(active_modal)
                && active_modal != ActiveModal::CommandPalette
            {
                return;
            }
        }

        let mods = GpuiModifiers {
            control: keystroke.modifiers.control,
            alt: keystroke.modifiers.alt,
            shift: keystroke.modifiers.shift,
            platform: keystroke.modifiers.platform,
        };

        if !self.command_palette.open {
            let global_action = self.keymap.read().resolve_global(&keystroke.key, &mods);
            if let Some(action) = global_action {
                self.dispatch_keymap_action(action, window, cx);
                return;
            }
            return;
        }

        let palette_hotkey = self.keymap.read().resolve_global(&keystroke.key, &mods)
            == Some(KeymapAction::CommandPalette);
        if palette_hotkey && self.command_palette.open {
            self.command_palette.open = false;
            cx.notify();
            return;
        }

        if keystroke.key == "escape" {
            if self.context_menu.is_some() {
                self.context_menu = None;
                cx.notify();
                return;
            }
            self.command_palette.open = false;
            self.command_palette.query.clear();
            self.command_palette.selected = 0;
            cx.notify();
            return;
        }
        if keystroke.key == "up" || keystroke.key == "arrowup" {
            self.command_palette.move_selection(-1);
            cx.notify();
            return;
        }
        if keystroke.key == "down" || keystroke.key == "arrowdown" {
            self.command_palette.move_selection(1);
            cx.notify();
            return;
        }
        if keystroke.key == "enter" {
            if let Some(action) = self.command_palette.selected_action() {
                self.handle_palette_action(action, window, cx);
            }
            return;
        }
        if keystroke.key == "backspace" {
            self.command_palette.query.pop();
            self.command_palette.selected = 0;
            cx.notify();
            return;
        }
        if let Some(ch) = &keystroke.key_char {
            if ch.chars().all(|c| !c.is_control()) {
                self.command_palette.query.push_str(ch);
                self.command_palette.selected = 0;
                cx.notify();
            }
        }
    }

    fn attempt_unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let password = self
            .lock_ui
            .update(cx, |ui, cx| ui.take_password(window, cx));
        if password.is_empty() {
            return;
        }
        let outcome = self.lock_screen.try_unlock(
            &password,
            self.vault.as_deref(),
            self.vault_gate.keyring_only(),
        );
        if outcome.is_success() {
            self.lock_ui.update(cx, |ui, _| ui.error_message.clear());
            self.status = match outcome {
                LockUnlockOutcome::KeyringOnlyDegraded => "已解锁（仅 Keyring 模式）".into(),
                _ => "保险库已解锁".into(),
            };
        } else if matches!(outcome, LockUnlockOutcome::WrongPassword) {
            self.lock_ui.update(cx, |ui, _| {
                ui.error_message = "主密码错误，请重试".into();
            });
        }
        cx.notify();
    }

    fn vault_startup_unlock_pending(&self) -> bool {
        self.vault_gate.vault_file_exists
            && self.vault.as_ref().is_some_and(|v| !v.is_unlocked())
            && !self.lock_screen.is_locked()
    }

    fn poll_vault_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.vault_gate.needs_initial_setup() {
            return;
        }
        let (submit, skip) = self
            .vault_setup_ui
            .update(cx, |ui, _| (ui.submit_pending, ui.skip_keyring_pending));
        if skip {
            self.vault_setup_ui.update(cx, |ui, _| {
                ui.skip_keyring_pending = false;
            });
            self.vault_gate.apply_keyring_only_skip();
            self.vault = None;
            self.lock_ui.update(cx, |ui, _| ui.keyring_only = true);
            self.status = "已跳过本地保险库 — 仅使用系统 Keyring".into();
            cx.notify();
            return;
        }
        if !submit {
            return;
        }
        self.vault_setup_ui
            .update(cx, |ui, _| ui.submit_pending = false);
        let (password, confirm) = self
            .vault_setup_ui
            .update(cx, |ui, cx| ui.take_passwords(window, cx));
        let Some(store) = self.vault.as_deref() else {
            return;
        };
        match create_vault_with_validated_password(store, &password, &confirm) {
            Ok(()) => {
                self.vault_gate.apply_vault_created();
                self.vault_setup_ui
                    .update(cx, |ui, _| ui.error_message.clear());
                self.lock_screen = LockScreenController::new(LockScreenConfig::default());
                self.status = "本地保险库已创建并解锁".into();
            }
            Err(VaultOperationError::Validation(issue)) => {
                self.vault_setup_ui.update(cx, |ui, _| {
                    ui.error_message = issue.user_message().into();
                });
            }
            Err(VaultOperationError::Storage(msg)) => {
                self.vault_setup_ui.update(cx, |ui, _| {
                    ui.error_message = format!("创建保险库失败: {msg}");
                });
            }
        }
        cx.notify();
    }

    fn poll_change_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (submit, cancel) = self
            .change_password_ui
            .update(cx, |ui, _| (ui.submit_pending, ui.cancel_pending));
        if cancel {
            self.change_password_ui.update(cx, |ui, _| ui.close_modal());
            cx.notify();
            return;
        }
        if !submit {
            return;
        }
        self.change_password_ui
            .update(cx, |ui, _| ui.submit_pending = false);
        let (current, new_pw, confirm) = self
            .change_password_ui
            .update(cx, |ui, cx| ui.take_fields(window, cx));
        let Some(store) = self.vault.as_deref() else {
            return;
        };
        match change_vault_password_validated(store, &current, &new_pw, &confirm) {
            Ok(()) => {
                self.change_password_ui.update(cx, |ui, _| ui.close_modal());
                self.status = "保险库主密码已更新".into();
            }
            Err(VaultOperationError::Validation(issue)) => {
                self.change_password_ui.update(cx, |ui, _| {
                    ui.error_message = issue.user_message().into();
                });
            }
            Err(VaultOperationError::Storage(msg)) => {
                self.change_password_ui.update(cx, |ui, _| {
                    ui.error_message = format!("修改失败: {msg}");
                });
            }
        }
        cx.notify();
    }

    fn poll_lock_ui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let submit = self.lock_ui.read(cx).submit_pending;
        if submit {
            self.lock_ui.update(cx, |ui, _| ui.submit_pending = false);
            self.attempt_unlock(window, cx);
        }
    }

    fn sync_paste_modal(&mut self, cx: &mut Context<Self>) {
        for term in self.terminals.values() {
            let view = term.read(cx).paste_pending_view();
            if !matches!(view, crate::vm::PasteConfirmView::Hidden) {
                self.modals.paste = view;
                return;
            }
        }
    }

    fn poll_modals(&mut self, cx: &mut Context<Self>) {
        if self.modals.host_approve_pending {
            self.modals.host_approve_pending = false;
            self.host_key.approve_current();
            if let Some((profile, profile_id, slot)) = self.pending_host_connect.take() {
                self.bridge.connect_profile(profile, profile_id, slot);
            }
            self.modals.host_key = HostKeyModal::None;
            cx.notify();
        }
        if self.modals.paste_confirm_pending {
            self.modals.paste_confirm_pending = false;
            for term in self.terminals.values() {
                term.update(cx, |t, cx| {
                    t.confirm_paste(cx);
                });
            }
            self.modals.paste = crate::vm::PasteConfirmView::Hidden;
            cx.notify();
        }
        if self.modals.paste_cancel_pending {
            self.modals.paste_cancel_pending = false;
            self.modals.paste = crate::vm::PasteConfirmView::Hidden;
            cx.notify();
        }
    }
}

impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.profiles_bootstrap_pending {
            self.profiles_bootstrap_pending = false;
            tracing::info!("first frame: bootstrapping profiles");
            self.reload_profiles(window, cx);
        }
        for ev in self.bridge.drain_events() {
            self.on_bridge_event(ev, cx);
        }
        self.poll_sidebar(window, cx);
        self.poll_welcome(window, cx);
        self.poll_profile_modal(window, cx);
        self.poll_tunnel_modal(cx);
        self.poll_sftp_panel(cx);
        self.poll_settings_modal(window, cx);
        self.poll_tunnel_panel(window, cx);
        self.tunnel_poll_frames = self.tunnel_poll_frames.saturating_add(1);
        if self.tunnel_poll_frames.is_multiple_of(45) {
            if let Some(profile_id) = self.active_profile {
                self.bridge.refresh_tunnels(profile_id);
            }
        }
        self.poll_tunnel_context(cx);
        self.poll_terminals(window, cx);
        self.sync_paste_modal(cx);
        self.poll_modals(cx);
        self.poll_vault_setup(window, cx);
        self.poll_change_password(window, cx);
        self.poll_lock_ui(window, cx);
        self.apply_tab_render_policies(cx);
        self.lock_screen.touch_activity();
        if self.lock_screen.tick_idle(self.vault.as_deref()) {
            cx.notify();
        }

        let setup_overlay = self.vault_gate.vault_setup_visible().then(|| {
            self.vault_setup_ui
                .update(cx, |ui, cx| ui.render_overlay(window, cx))
        });
        let show_lock = self.lock_screen.is_locked() || self.vault_startup_unlock_pending();
        let lock_overlay = show_lock.then(|| {
            self.lock_ui
                .update(cx, |ui, cx| ui.render_overlay(window, cx))
        });
        let change_password_modal = self
            .change_password_ui
            .update(cx, |ui, cx| ui.render_modal(window, cx));

        let health_snapshot = self.runtime_health_snapshot();
        let health_modal = runtime_health_ui::render_runtime_health_modal(
            self.health_modal_open,
            &health_snapshot,
            cx,
        );

        let host_modal = (!matches!(self.modals.host_key, HostKeyModal::None))
            .then(|| self.modals.render_host_key(cx))
            .flatten();
        let paste_modal = matches!(self.modals.host_key, HostKeyModal::None)
            .then(|| self.modals.render_paste(cx))
            .flatten();
        let custom_theme_ids: Vec<String> = self
            .theme_loader
            .catalog()
            .iter()
            .filter(|e| e.id != WHEELTERM_DARK_ID && e.id != WHEELTERM_LIGHT_ID)
            .map(|e| e.id.clone())
            .collect();
        let settings_overlay =
            SettingsModalUi::render_overlay(&self.settings_modal, &custom_theme_ids, cx);
        let theme = cx.theme();
        let sync_on = self.sync_active_for_toolbar();
        let tunnel_count = self.tunnel_totals.active_tunnels;
        let zoom_pct = (self.ui_zoom.scale * 100.0).round() as i32;
        let left_status = truncate_status_end(&status_bar_left_text(&self.status, zoom_pct), 72);
        let status_bar = div()
            .id("status-bar")
            .flex_shrink_0()
            .h(px(STATUS_BAR_HEIGHT_PX))
            .w_full()
            .px_2()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .bg(theme.secondary)
            .text_color(theme.secondary_foreground)
            .text_size(px(12.))
            .child(
                div()
                    .id("status-left")
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("status-left-text")
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(left_status),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id("health-summary")
                            .child(status_bar_center_metrics(&health_snapshot)),
                    )
                    .child(format!("Tunnels: {tunnel_count}"))
                    .child(if sync_on { "Sync: on" } else { "Sync: off" })
                    .child(
                        div()
                            .id("open-logs")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_palette_action(
                                    PaletteAction::OpenLogsFolder,
                                    window,
                                    cx,
                                );
                            }))
                            .child("Logs"),
                    )
                    .child(
                        div()
                            .id("export-diagnostics")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_palette_action(
                                    PaletteAction::ExportDiagnosticsBundle,
                                    window,
                                    cx,
                                );
                            }))
                            .child("Diag ZIP"),
                    )
                    .child(
                        div()
                            .id("runtime-health")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_palette_action(
                                    PaletteAction::ShowRuntimeHealth,
                                    window,
                                    cx,
                                );
                            }))
                            .child("Health"),
                    )
                    .child(
                        div()
                            .id("lock-screen")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.dispatch_keymap_action(KeymapAction::LockScreen, window, cx);
                            }))
                            .child("Lock"),
                    ),
            );
        let show_in_window_menu = !cfg!(target_os = "macos");
        let menu_bar = show_in_window_menu.then(|| {
            InWindowMenuBar::render(
                self.open_menu_index,
                &*self.keymap.read(),
                cx,
                |this, idx, _, cx| {
                    this.open_menu_index = if this.open_menu_index == Some(idx) {
                        None
                    } else {
                        Some(idx)
                    };
                    cx.notify();
                },
            )
        });
        let menu_dropdown = show_in_window_menu
            .then(|| self.open_menu_index)
            .flatten()
            .map(|idx| {
                let extra_themes = if idx == 3 {
                    self.theme_loader
                        .catalog()
                        .iter()
                        .filter(|e| !e.builtin)
                        .map(|e| format!("Theme: {}", e.display_name))
                        .collect::<Vec<_>>()
                } else {
                    Vec::new()
                };
                InWindowMenuBar::render_dropdown(
                    idx,
                    &*self.keymap.read(),
                    &extra_themes,
                    cx,
                    |this, action, window, cx| {
                        this.handle_menu_action(action, window, cx);
                    },
                )
            });
        let toolbar = MainToolbar::render(
            &*self.keymap.read(),
            sync_on,
            cx,
            |this, action, window, cx| {
                this.handle_toolbar_action(action, window, cx);
            },
        );
        const WORKSPACE_MAIN_W: f32 = 900.0;
        const WORKSPACE_MAIN_H: f32 = 560.0;
        let main_origin_x = ACTIVITY_RAIL_WIDTH_PX
            + if self.chrome.sidebar_visible {
                self.chrome.sidebar_width_px
            } else {
                0.0
            };
        let split_handle_layouts = layout_split_handles(
            &self.connection_flow.dock.layout,
            WORKSPACE_MAIN_W,
            WORKSPACE_MAIN_H,
        );
        let split_drag_path = self.split_drag.as_ref().map(|d| d.path.clone());
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    this.handle_global_keystroke(&event.keystroke, window, cx);
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .when_some(menu_bar, |col, bar| col.child(bar))
                    .child(toolbar)
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(0.))
                            .w_full()
                            .flex()
                            .child(ActivityRail::render(
                                self.chrome.active_view,
                                cx,
                                |this, view, window, cx| {
                                    this.select_activity_view(view, window, cx);
                                },
                            ))
                            .relative()
                            .flex_1()
                            .min_w(px(0.))
                            .child(self.dock.clone())
                            .children(split_handle_layouts.into_iter().map(|mut layout| {
                                layout.center_x += main_origin_x;
                                let path = layout.path.clone();
                                let active = split_drag_path
                                    .as_ref()
                                    .is_some_and(|active_path| active_path == &path);
                                split_resize_handle(
                                    &layout,
                                    active,
                                    cx,
                                    |this, mut payload, _, cx| {
                                        if let Some((axis, ratio)) = split_at_path(
                                            &this.connection_flow.dock.layout,
                                            &payload.path,
                                        ) {
                                            payload.axis = axis;
                                            payload.ratio_at_press = ratio;
                                            payload.span_px = match axis {
                                                SplitAxis::Horizontal => WORKSPACE_MAIN_W,
                                                SplitAxis::Vertical => WORKSPACE_MAIN_H,
                                            };
                                        }
                                        this.split_drag = Some(payload);
                                        cx.notify();
                                    },
                                    |this, pointer_main, window, cx| {
                                        let Some(drag) = this.split_drag.as_ref() else {
                                            return;
                                        };
                                        let delta = pointer_main - drag.press_main;
                                        let new_ratio = split_ratio_after_drag(
                                            drag.axis,
                                            drag.span_px,
                                            drag.ratio_at_press,
                                            delta,
                                        );
                                        apply_split_ratio(
                                            &mut this.connection_flow.dock.layout,
                                            &drag.path,
                                            new_ratio,
                                        );
                                        this.apply_dock_layout(window, cx);
                                        cx.notify();
                                    },
                                    |this, window, cx| {
                                        if this.split_drag.take().is_some() {
                                            this.persist_workspace();
                                        }
                                        cx.notify();
                                    },
                                    |this, path, window, cx| {
                                        reset_split_at_path(
                                            &mut this.connection_flow.dock.layout,
                                            &path,
                                        );
                                        this.apply_dock_layout(window, cx);
                                        this.persist_workspace();
                                        cx.notify();
                                    },
                                )
                            }))
                            .when(self.chrome.sidebar_visible, |col| {
                                let handle_left = ACTIVITY_RAIL_WIDTH_PX
                                    + self.chrome.sidebar_width_px
                                    - crate::vm::SPLIT_HANDLE_HIT_PX * 0.5;
                                col.child(
                                    div()
                                        .absolute()
                                        .left(px(handle_left))
                                        .top(px(0.))
                                        .bottom(px(0.))
                                        .child(sidebar_resize_handle(
                                            self.sidebar_drag.is_some(),
                                            cx,
                                            |this, mut payload, _, cx| {
                                                payload.width_at_press =
                                                    this.chrome.sidebar_width_px;
                                                this.sidebar_drag = Some(payload);
                                                cx.notify();
                                            },
                                            |this, pointer_x, window, cx| {
                                                let Some(drag) = this.sidebar_drag else {
                                                    return;
                                                };
                                                let delta = pointer_x - drag.press_x;
                                                this.chrome.set_sidebar_width(
                                                    sidebar_width_after_drag(
                                                        drag.width_at_press,
                                                        delta,
                                                    ),
                                                );
                                                this.apply_dock_layout(window, cx);
                                                cx.notify();
                                            },
                                            |this, window, cx| {
                                                if this.sidebar_drag.take().is_some() {
                                                    this.persist_workspace();
                                                }
                                                cx.notify();
                                            },
                                        )),
                                )
                            }),
                    )
                    .child(status_bar),
            )
            .when_some(menu_dropdown, |el, menu| el.child(menu))
            .when_some(host_modal, |el, m| el.child(m))
            .when_some(paste_modal, |el, m| el.child(m))
            .when_some(
                command_palette_ui::render_command_palette(&self.command_palette, cx),
                |el, palette| el.child(palette),
            )
            .when_some(setup_overlay, |el, overlay| el.child(overlay))
            .when_some(lock_overlay, |el, overlay| el.child(overlay))
            .when_some(change_password_modal, |el, m| el.child(m))
            .when_some(health_modal, |el, m| el.child(m))
            .when_some(
                ProfileModalUi::render_delete_overlay(&self.profile_modal, cx),
                |el, m| el.child(m),
            )
            .when_some(
                ProfileModalUi::render_form_overlay(&self.profile_modal, cx),
                |el, m| el.child(m),
            )
            .when_some(
                TunnelModalUi::render_overlay(&self.tunnel_modal, cx),
                |el, m| el.child(m),
            )
            .when_some(settings_overlay, |el, m| el.child(m))
            .when_some(
                render_context_menu(
                    self.context_menu.as_ref(),
                    cx,
                    |this, action, window, cx| {
                        this.handle_context_menu_action(action, window, cx);
                    },
                    |this, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    },
                ),
                |el, menu| el.child(menu),
            )
    }
}

impl EventEmitter<PanelEvent> for AppState {}
impl Focusable for AppState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

use terminal_view::TerminalPanel;
