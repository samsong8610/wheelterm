//! SSH profile create / edit form (secrets held only in memory until saved).

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Window};
use wheelterm_core::ProfileId;

use crate::vm::{default_ssh_draft, SshAuthMethod, SshProfileDraft};
use wheelterm_transport_ssh::parse_proxy_jump_spec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileFormMode {
    Create,
    Edit(ProfileId),
}

pub struct ProfileFormPanel {
    focus: FocusHandle,
    pub mode: ProfileFormMode,
    pub draft: SshProfileDraft,
    pub auth_method: SshAuthMethod,
    name: Entity<InputState>,
    host: Entity<InputState>,
    port: Entity<InputState>,
    user: Entity<InputState>,
    password: Entity<InputState>,
    key_path: Entity<InputState>,
    passphrase: Entity<InputState>,
    proxy_jump: Entity<InputState>,
    pub save_requested: bool,
    pub cancel_requested: bool,
    message: String,
}

impl ProfileFormPanel {
    pub fn new(mode: ProfileFormMode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            mode,
            draft: default_ssh_draft(),
            auth_method: SshAuthMethod::Password,
            name: cx.new(|cx| InputState::new(window, cx)),
            host: cx.new(|cx| InputState::new(window, cx)),
            port: cx.new(|cx| InputState::new(window, cx)),
            user: cx.new(|cx| InputState::new(window, cx)),
            password: cx.new(|cx| InputState::new(window, cx)),
            key_path: cx.new(|cx| InputState::new(window, cx)),
            passphrase: cx.new(|cx| InputState::new(window, cx)),
            proxy_jump: cx.new(|cx| InputState::new(window, cx)),
            save_requested: false,
            cancel_requested: false,
            message: String::new(),
        }
    }

    pub fn load_draft(&mut self, draft: SshProfileDraft, cx: &mut Context<Self>) {
        self.auth_method = draft.auth_method;
        self.draft = draft;
        cx.notify();
    }

    pub fn sync_from_inputs(&mut self, cx: &App) {
        self.draft.name = self.name.read(cx).value().to_string();
        self.draft.host = self.host.read(cx).value().to_string();
        self.draft.username = self.user.read(cx).value().to_string();
        self.draft.port = self.port.read(cx).value().parse().unwrap_or(22);
        self.draft.auth_method = self.auth_method;
        self.draft.password = {
            let v = self.password.read(cx).value().to_string();
            if v.is_empty() {
                None
            } else {
                Some(v)
            }
        };
        self.draft.private_key_path = {
            let v = self.key_path.read(cx).value().to_string();
            if v.is_empty() {
                None
            } else {
                Some(v)
            }
        };
        self.draft.key_passphrase = {
            let v = self.passphrase.read(cx).value().to_string();
            if v.is_empty() {
                None
            } else {
                Some(v)
            }
        };
        self.draft.agent_forwarding = false;
        self.draft.use_ssh_agent = self.auth_method == SshAuthMethod::SshAgent;
        let jump = self.proxy_jump.read(cx).value().to_string();
        self.draft.proxy_jump = parse_proxy_jump_spec(&jump);
    }

    pub fn set_message(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.message = msg.into();
        cx.notify();
    }
}

impl BasePanel for ProfileFormPanel {
    fn panel_name(&self) -> &'static str {
        "profile-form"
    }
}

impl Panel for ProfileFormPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match self.mode {
            ProfileFormMode::Create => "New SSH Profile",
            ProfileFormMode::Edit(_) => "Edit SSH Profile",
        }
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }
}

impl EventEmitter<PanelEvent> for ProfileFormPanel {}
impl Focusable for ProfileFormPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ProfileFormPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("profile-form")
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .text_size(px(13.))
            .track_focus(&self.focus)
            .child("Name")
            .child(Input::new(&self.name))
            .child("Host")
            .child(Input::new(&self.host))
            .child("Port")
            .child(Input::new(&self.port))
            .child("Username")
            .child(Input::new(&self.user))
            .child("ProxyJump (comma-separated, e.g. bastion:22,user@jump:2222)")
            .child(Input::new(&self.proxy_jump))
            .child("Auth: password / key / agent")
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(auth_btn(cx, SshAuthMethod::Password, "Password"))
                    .child(auth_btn(cx, SshAuthMethod::PrivateKey, "Private key"))
                    .child(auth_btn(cx, SshAuthMethod::SshAgent, "SSH Agent")),
            )
            .when(self.auth_method == SshAuthMethod::Password, |el| {
                el.child("Password (stored in keyring/vault)")
                    .child(Input::new(&self.password))
            })
            .when(self.auth_method == SshAuthMethod::PrivateKey, |el| {
                el.child("Private key path")
                    .child(Input::new(&self.key_path))
                    .child("Passphrase (secret store)")
                    .child(Input::new(&self.passphrase))
            })
            .child("SSH agent forwarding is OFF by default (not exposed in MVP form).")
            .when(!self.message.is_empty(), |el| {
                el.child(div().text_color(rgb(0xff8888)).child(self.message.clone()))
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("save-profile")
                            .cursor_pointer()
                            .px_2()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sync_from_inputs(cx);
                                this.save_requested = true;
                                cx.notify();
                            }))
                            .child("Save"),
                    )
                    .child(
                        div()
                            .id("cancel-profile")
                            .cursor_pointer()
                            .px_2()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cancel_requested = true;
                                cx.notify();
                            }))
                            .child("Cancel"),
                    ),
            )
    }
}

fn auth_btn(
    cx: &mut Context<ProfileFormPanel>,
    method: SshAuthMethod,
    label: &'static str,
) -> impl IntoElement {
    div()
        .id(label)
        .cursor_pointer()
        .px_2()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.auth_method = method;
            cx.notify();
        }))
        .child(label)
}
