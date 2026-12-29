//! Phase 1 GPUI — profile tree, dock tabs/splits, tunnels, security modals.

mod bridge;
mod modals;
mod profile_form;
mod session_sidebar;
mod sftp_panel;
mod ssh_import_modal;
mod terminal_view;
mod transport_forms;
mod tunnel_dock;

use std::collections::HashMap;
use std::sync::Arc;

use bridge::{SessionBridge, UiSessionEvent};
use gpui_kit::component::dock::{
    panel_handle, BasePanel, DockArea, DockLayout, DockSkin, Panel, PanelEvent,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Window,
    WindowOptions,
};
use modals::ModalLayer;
use profile_form::{ProfileFormMode, ProfileFormPanel};
use session_sidebar::{SessionSidebar, SidebarAction};
use transport_forms::{TransportFormKind, TransportFormMode, TransportProfileFormPanel};
use tunnel_dock::{TunnelDockPanel, TunnelPanelAction};
use uuid::Uuid;
use wheelterm_core::{Profile, ProfileId, TransportConfig};
use wheelterm_storage::{KeyringSecretStore, SqliteProfileStore};
use wheelterm_terminal::TerminalEngine;

use crate::vm::{
    connect_and_open_terminal, local_shell_draft_from_profile, registry_with_transports,
    serial_draft_from_profile, ConnectionFlowController, HostKeyConfirmController, HostKeyModal,
    MemorySecretStore, ProfileEditorService, SessionIntent, SessionPlan, SessionTreeModel,
    SplitAxis, SshAuthMethod, SshProfileDraft,
};

pub use bridge::SessionBridge as Bridge;

pub fn run() {
    gpui_kit::application().run(|cx: &mut App| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| AppState::new(window, cx))
        })
        .detach();
    });
}

pub struct AppState {
    focus: FocusHandle,
    dock: Entity<DockArea>,
    bridge: Arc<SessionBridge>,
    host_key: HostKeyConfirmController,
    modals: ModalLayer,
    connection_flow: ConnectionFlowController,
    profile_service: ProfileEditorService<SqliteProfileStore, KeyringSecretStore>,
    profiles: HashMap<ProfileId, Profile>,
    sidebar: Entity<SessionSidebar>,
    tunnel_panel: Entity<TunnelDockPanel>,
    profile_form: Option<Entity<ProfileFormPanel>>,
    transport_form: Option<Entity<TransportProfileFormPanel>>,
    terminals: HashMap<usize, Entity<TerminalPanel>>,
    active_profile: Option<ProfileId>,
    status: String,
    pending_host_connect: Option<(Profile, ProfileId, usize)>,
}

impl AppState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let data_dir = dirs::data_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("wheelterm");
        let _ = std::fs::create_dir_all(&data_dir);
        let db_path = data_dir.join("profiles.db");
        let profile_store = SqliteProfileStore::open(&db_path)
            .unwrap_or_else(|_| SqliteProfileStore::memory_stub());
        let secret_store = KeyringSecretStore::new("wheelterm");

        let host_key = HostKeyConfirmController::default();
        let bridge = Arc::new(SessionBridge::new(host_key.approved_set()));
        let (area, skin) = DockSkin::dock_area("wheelterm-main", None, window, cx);
        skin.set_panel_style(gpui_kit::component::dock::PanelStyle::TabBar, cx);

        let sidebar = cx.new(|cx| SessionSidebar::new(window, cx));
        let tunnel_panel = cx.new(|cx| TunnelDockPanel::new(window, cx));

        let layout = DockLayout::h_split()
            .child(
                DockLayout::h_split()
                    .child(
                        DockLayout::tabs().panel_view(panel_handle(sidebar.clone()), cx),
                        None,
                    )
                    .child(
                        DockLayout::tabs().panel_view(panel_handle(tunnel_panel.clone()), cx),
                        None,
                    ),
                None,
            )
            .child(DockLayout::tabs(), None);
        area.update(cx, |dock, cx| dock.set_center(layout, window, cx));

        let mut state = Self {
            focus: cx.focus_handle(),
            dock: area,
            bridge: bridge.clone(),
            host_key,
            modals: ModalLayer::default(),
            connection_flow: ConnectionFlowController::default(),
            profile_service: ProfileEditorService::new(profile_store, secret_store),
            profiles: HashMap::new(),
            sidebar,
            tunnel_panel,
            profile_form: None,
            transport_form: None,
            terminals: HashMap::new(),
            active_profile: None,
            status: String::from("Ready"),
            pending_host_connect: None,
        };
        state.reload_profiles(window, cx);
        state.spawn_bridge(window, cx);
        state
    }

    fn spawn_bridge(&self, _window: &mut Window, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |_, cx| {
            bridge.run_event_loop(cx).await;
        })
        .detach();
    }

    fn reload_profiles(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let rt = tokio::runtime::Runtime::new().ok();
        if let Some(rt) = rt {
            if let Ok((groups, profiles)) = rt.block_on(self.profile_service.load_tree_source()) {
                self.profiles = profiles.iter().map(|p| (p.id, p.clone())).collect();
                let tree = SessionTreeModel::rebuild(&groups, &profiles);
                self.sidebar.update(cx, |s, _| s.set_tree(tree));
            }
        }
    }

    fn on_bridge_event(&mut self, ev: UiSessionEvent, cx: &mut Context<Self>) {
        match ev {
            UiSessionEvent::Output { slot, bytes } => {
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
                self.connection_flow
                    .dock
                    .register_connection(profile_id, Uuid::new_v4());
                self.active_profile = Some(profile_id);
                self.tunnel_panel
                    .update(cx, |p, _| p.set_profile(profile_id));
                self.status = format!("Connected {profile_id}");
                cx.notify();
            }
            UiSessionEvent::TunnelsUpdated {
                profile_id,
                snapshots,
            } => {
                if self.active_profile == Some(profile_id) {
                    self.tunnel_panel
                        .update(cx, |p, _| p.sync_snapshots(&snapshots));
                }
                cx.notify();
            }
            UiSessionEvent::Status { message } => {
                self.status = message;
                cx.notify();
            }
            UiSessionEvent::ShellReady { .. }
            | UiSessionEvent::Resized { .. }
            | UiSessionEvent::Disconnected { .. } => {
                cx.notify();
            }
        }
    }

    fn poll_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let action = self.sidebar.update(cx, |s, _| s.take_action());
        if let Some(action) = action {
            match action {
                SidebarAction::OpenProfile(id) => self.open_profile(id, window, cx),
                SidebarAction::NewMultiplexedShell(id) => {
                    self.open_multiplex(id, window, cx);
                }
                SidebarAction::NewProfile => {
                    self.show_profile_form(ProfileFormMode::Create, window, cx)
                }
                SidebarAction::NewSerialProfile => {
                    self.show_transport_form(
                        TransportFormMode::Create(TransportFormKind::Serial),
                        window,
                        cx,
                    );
                }
                SidebarAction::NewLocalShellProfile => {
                    self.show_transport_form(
                        TransportFormMode::Create(TransportFormKind::LocalShell),
                        window,
                        cx,
                    );
                }
                SidebarAction::EditProfile(id) => {
                    if let Some(profile) = self.profiles.get(&id) {
                        match profile.transport {
                            TransportConfig::Ssh(_) => {
                                self.show_profile_form(ProfileFormMode::Edit(id), window, cx);
                            }
                            TransportConfig::Serial(_) => {
                                self.show_transport_form(
                                    TransportFormMode::Edit(id, TransportFormKind::Serial),
                                    window,
                                    cx,
                                );
                            }
                            TransportConfig::LocalShell(_) => {
                                self.show_transport_form(
                                    TransportFormMode::Edit(id, TransportFormKind::LocalShell),
                                    window,
                                    cx,
                                );
                            }
                        }
                    }
                }
                SidebarAction::DeleteProfile(id) => {
                    let rt = tokio::runtime::Runtime::new().unwrap();
                    let _ = rt.block_on(self.profile_service.delete_profile(id));
                    self.reload_profiles(window, cx);
                }
            }
        }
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
            SessionPlan::ConnectAndOpenTab { slot, .. }
            | SessionPlan::OpenTabOnExisting { slot, .. } => {
                let profile = match self.profiles.get(&profile_id) {
                    Some(p) => p.clone(),
                    None => return,
                };
                let rt = tokio::runtime::Runtime::new().unwrap();
                let resolved = rt
                    .block_on(self.profile_service.resolve_for_connect(&profile))
                    .unwrap_or(profile);
                let title = resolved.name.clone();
                self.open_terminal_tab(slot, title.clone(), window, cx);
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
                            let rt = tokio::runtime::Runtime::new().unwrap();
                            let registry = registry_with_transports();
                            match rt.block_on(connect_and_open_terminal(&registry, &resolved)) {
                                Ok(_) => {
                                    self.connection_flow
                                        .dock
                                        .register_connection(profile_id, Uuid::new_v4());
                                    self.status = format!("Connected {title}");
                                }
                                Err(err) => {
                                    self.status = format!("Connect failed: {err}");
                                }
                            }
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let term = cx.new(|cx| TerminalPanel::new(title, slot, self.bridge.clone(), window, cx));
        self.terminals.insert(slot, term.clone());
        self.dock.update(cx, |dock, cx| {
            let layout = DockLayout::tabs().panel_view(panel_handle(term), cx);
            dock.set_center(layout, window, cx);
        });
        cx.notify();
    }

    fn show_profile_form(
        &mut self,
        mode: ProfileFormMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let form = cx.new(|cx| ProfileFormPanel::new(mode, window, cx));
        if let ProfileFormMode::Edit(id) = mode {
            if let Some(profile) = self.profiles.get(&id) {
                if let TransportConfig::Ssh(ssh) = &profile.transport {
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
                        ..Default::default()
                    };
                    form.update(cx, |f, cx| f.load_draft(draft, cx));
                }
            }
        }
        self.profile_form = Some(form.clone());
        self.dock.update(cx, |dock, cx| {
            let layout = DockLayout::tabs().panel_view(panel_handle(form), cx);
            dock.set_center(layout, window, cx);
        });
    }

    fn show_transport_form(
        &mut self,
        mode: TransportFormMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let form = cx.new(|cx| TransportProfileFormPanel::new(mode, window, cx));
        if let TransportFormMode::Edit(id, kind) = mode {
            if let Some(profile) = self.profiles.get(&id) {
                form.update(cx, |f, _| match kind {
                    TransportFormKind::Serial => {
                        if let Ok(draft) = serial_draft_from_profile(profile) {
                            f.serial_draft = draft;
                        }
                    }
                    TransportFormKind::LocalShell => {
                        if let Ok(draft) = local_shell_draft_from_profile(profile) {
                            f.local_draft = draft;
                        }
                    }
                });
            }
        }
        self.transport_form = Some(form.clone());
        self.profile_form = None;
        self.dock.update(cx, |dock, cx| {
            let layout = DockLayout::tabs().panel_view(panel_handle(form), cx);
            dock.set_center(layout, window, cx);
        });
    }

    fn poll_transport_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form_ent) = self.transport_form.clone() else {
            return;
        };
        let (save, cancel, mode, serial, local) = form_ent.update(cx, |f, cx| {
            f.sync_from_inputs(cx);
            (
                f.save_requested,
                f.cancel_requested,
                f.mode,
                f.serial_draft.clone(),
                f.local_draft.clone(),
            )
        });
        if cancel {
            self.transport_form = None;
            cx.notify();
            return;
        }
        if save {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let existing = match mode {
                TransportFormMode::Edit(id, _) => Some(id),
                TransportFormMode::Create(_) => None,
            };
            let result = match mode {
                TransportFormMode::Create(TransportFormKind::Serial)
                | TransportFormMode::Edit(_, TransportFormKind::Serial) => {
                    rt.block_on(self.profile_service.save_serial_profile(existing, &serial))
                }
                TransportFormMode::Create(TransportFormKind::LocalShell)
                | TransportFormMode::Edit(_, TransportFormKind::LocalShell) => rt.block_on(
                    self.profile_service
                        .save_local_shell_profile(existing, &local),
                ),
            };
            match result {
                Ok(profile) => {
                    self.profiles.insert(profile.id, profile);
                    self.transport_form = None;
                    self.reload_profiles(window, cx);
                }
                Err(err) => {
                    form_ent.update(cx, |f, cx| {
                        f.set_message(err.to_string(), cx);
                        f.save_requested = false;
                    });
                }
            }
            cx.notify();
        }
    }

    fn poll_profile_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form_ent) = self.profile_form.clone() else {
            return;
        };
        let (save, cancel, mode, draft) = form_ent.update(cx, |f, cx| {
            f.sync_from_inputs(cx);
            (
                f.save_requested,
                f.cancel_requested,
                f.mode,
                f.draft.clone(),
            )
        });
        if cancel {
            self.profile_form = None;
            cx.notify();
            return;
        }
        if save {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let existing = match mode {
                ProfileFormMode::Edit(id) => Some(id),
                ProfileFormMode::Create => None,
            };
            match rt.block_on(self.profile_service.save_ssh_profile(existing, &draft)) {
                Ok(profile) => {
                    self.profiles.insert(profile.id, profile);
                    self.profile_form = None;
                    self.reload_profiles(window, cx);
                }
                Err(err) => {
                    form_ent.update(cx, |f, cx| {
                        f.set_message(err.to_string(), cx);
                        f.save_requested = false;
                    });
                }
            }
            cx.notify();
        }
    }

    fn poll_tunnel_panel(&mut self, cx: &mut Context<Self>) {
        let action = self.tunnel_panel.update(cx, |p, _| p.take_action());
        let Some(profile_id) = self.active_profile else {
            return;
        };
        if let Some(action) = action {
            match action {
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
        cx.notify();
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
        for ev in self.bridge.drain_events() {
            self.on_bridge_event(ev, cx);
        }
        self.poll_sidebar(window, cx);
        self.poll_profile_form(window, cx);
        self.poll_transport_form(window, cx);
        self.poll_tunnel_panel(cx);
        self.sync_paste_modal(cx);
        self.poll_modals(cx);

        let host_modal = (!matches!(self.modals.host_key, HostKeyModal::None))
            .then(|| self.modals.render_host_key(cx))
            .flatten();
        let paste_modal = matches!(self.modals.host_key, HostKeyModal::None)
            .then(|| self.modals.render_paste(cx))
            .flatten();
        div()
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .child(self.dock.clone())
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .p_2()
                    .flex()
                    .gap_2()
                    .child(self.status.clone())
                    .child(
                        div()
                            .id("split-h")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.split_dock(SplitAxis::Horizontal, window, cx);
                            }))
                            .child("Split H"),
                    )
                    .child(
                        div()
                            .id("split-v")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.split_dock(SplitAxis::Vertical, window, cx);
                            }))
                            .child("Split V"),
                    ),
            )
            .when_some(host_modal, |el, m| el.child(m))
            .when_some(paste_modal, |el, m| el.child(m))
    }
}

impl EventEmitter<PanelEvent> for AppState {}
impl Focusable for AppState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

use terminal_view::TerminalPanel;
