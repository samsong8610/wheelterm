//! Unified profile create/edit modal (SSH / Serial / Local Shell).

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, App, Context, Entity, FocusHandle, Focusable, Window};

use crate::vm::{
    DeleteProfileConfirm, ProfileFormIntent, ProfileProtocol, SshAuthMethod,
    UnifiedProfileFormState,
};

use super::ui_theme::{modal_card_surface, primary_button_surface, unified_modal_root};

pub struct ProfileModalUi {
    focus: FocusHandle,
    pub form: Option<UnifiedProfileFormState>,
    pub delete_confirm: Option<DeleteProfileConfirm>,
    name: Entity<InputState>,
    group: Entity<InputState>,
    host: Entity<InputState>,
    port: Entity<InputState>,
    user: Entity<InputState>,
    password: Entity<InputState>,
    key_path: Entity<InputState>,
    passphrase: Entity<InputState>,
    proxy_jump: Entity<InputState>,
    serial_port: Entity<InputState>,
    baud: Entity<InputState>,
    shell_path: Entity<InputState>,
    work_dir: Entity<InputState>,
    pub save_pending: bool,
    pub cancel_pending: bool,
    pub delete_confirm_pending: bool,
    pub delete_cancel_pending: bool,
}

impl ProfileModalUi {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            form: None,
            delete_confirm: None,
            name: cx.new(|cx| InputState::new(window, cx)),
            group: cx.new(|cx| InputState::new(window, cx)),
            host: cx.new(|cx| InputState::new(window, cx)),
            port: cx.new(|cx| InputState::new(window, cx)),
            user: cx.new(|cx| InputState::new(window, cx)),
            password: cx.new(|cx| InputState::new(window, cx)),
            key_path: cx.new(|cx| InputState::new(window, cx)),
            passphrase: cx.new(|cx| InputState::new(window, cx)),
            proxy_jump: cx.new(|cx| InputState::new(window, cx)),
            serial_port: cx.new(|cx| InputState::new(window, cx)),
            baud: cx.new(|cx| InputState::new(window, cx)),
            shell_path: cx.new(|cx| InputState::new(window, cx)),
            work_dir: cx.new(|cx| InputState::new(window, cx)),
            save_pending: false,
            cancel_pending: false,
            delete_confirm_pending: false,
            delete_cancel_pending: false,
        }
    }

    pub fn open_form(
        &mut self,
        form: UnifiedProfileFormState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let f = &form.fields;
        self.push_inputs(window, cx, f);
        self.form = Some(form);
        cx.notify();
    }

    fn push_inputs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: &crate::vm::UnifiedProfileFormFields,
    ) {
        set_input(&self.name, &f.name, window, cx);
        set_input(&self.group, &f.group_name, window, cx);
        set_input(&self.host, &f.host, window, cx);
        set_input(&self.port, &f.port, window, cx);
        set_input(&self.user, &f.username, window, cx);
        set_input(&self.password, &f.password, window, cx);
        set_input(&self.key_path, &f.private_key_path, window, cx);
        set_input(&self.passphrase, &f.key_passphrase, window, cx);
        set_input(&self.proxy_jump, &f.proxy_jump, window, cx);
        set_input(&self.serial_port, &f.serial_port, window, cx);
        set_input(&self.baud, &f.baud_rate, window, cx);
        set_input(&self.shell_path, &f.shell_path, window, cx);
        set_input(&self.work_dir, &f.working_dir, window, cx);
    }

    pub fn sync_from_inputs(&mut self, cx: &App) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let f = &mut form.fields;
        f.name = self.name.read(cx).value().to_string();
        f.group_name = self.group.read(cx).value().to_string();
        f.host = self.host.read(cx).value().to_string();
        f.port = self.port.read(cx).value().to_string();
        f.username = self.user.read(cx).value().to_string();
        f.password = self.password.read(cx).value().to_string();
        f.private_key_path = self.key_path.read(cx).value().to_string();
        f.key_passphrase = self.passphrase.read(cx).value().to_string();
        f.proxy_jump = self.proxy_jump.read(cx).value().to_string();
        f.serial_port = self.serial_port.read(cx).value().to_string();
        f.baud_rate = self.baud.read(cx).value().to_string();
        f.shell_path = self.shell_path.read(cx).value().to_string();
        f.working_dir = self.work_dir.read(cx).value().to_string();
    }

    pub fn render_delete_overlay(
        modal: &Entity<ProfileModalUi>,
        cx: &mut Context<crate::gui::AppState>,
    ) -> Option<impl IntoElement> {
        let delete = modal
            .read(cx)
            .delete_confirm
            .as_ref()
            .filter(|d| d.visible)?
            .clone();
        Some(render_delete_confirm(&delete, cx))
    }

    pub fn render_form_overlay(
        modal: &Entity<ProfileModalUi>,
        cx: &mut Context<crate::gui::AppState>,
    ) -> Option<impl IntoElement> {
        let form = modal.read(cx).form.as_ref().filter(|f| f.visible)?.clone();
        let auth_method = form.fields.auth_method;
        let protocol = form.fields.protocol;
        let edit_mode = matches!(form.intent, ProfileFormIntent::Edit(_));
        let title = match form.intent {
            ProfileFormIntent::Create { .. } => "New Profile",
            ProfileFormIntent::Edit(_) => "Edit Profile",
        };
        let errors = form.errors;
        let (card_bg, card_border, card_fg) = modal_card_surface(cx);
        let (primary_bg, primary_fg) = primary_button_surface(cx);
        Some(unified_modal_root(
            div()
                .id("profile-modal")
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .w(px(480.))
                .max_h(px(560.))
                .overflow_y_scroll()
                .bg(card_bg)
                .border_1()
                .border_color(card_border)
                .text_color(card_fg)
                .text_size(px(13.))
                .track_focus(&modal.read(cx).focus)
                .child(title)
                .child(field_label("Name", errors.name.as_deref()))
                .child(Input::new(&modal.read(cx).name))
                .child(field_label("Group (optional)", None))
                .child(Input::new(&modal.read(cx).group))
                .child("Protocol")
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(proto_btn(
                            cx,
                            modal,
                            ProfileProtocol::Ssh,
                            "SSH",
                            edit_mode,
                            protocol,
                        ))
                        .child(proto_btn(
                            cx,
                            modal,
                            ProfileProtocol::Serial,
                            "Serial",
                            edit_mode,
                            protocol,
                        ))
                        .child(proto_btn(
                            cx,
                            modal,
                            ProfileProtocol::LocalShell,
                            "Local",
                            edit_mode,
                            protocol,
                        )),
                )
                .when(protocol == ProfileProtocol::Ssh, |el| {
                    el.child(field_label("Host", errors.host.as_deref()))
                        .child(Input::new(&modal.read(cx).host))
                        .child(field_label("Port", errors.port.as_deref()))
                        .child(Input::new(&modal.read(cx).port))
                        .child(field_label("Username", errors.username.as_deref()))
                        .child(Input::new(&modal.read(cx).user))
                        .child("ProxyJump (optional)")
                        .child(Input::new(&modal.read(cx).proxy_jump))
                        .child("Authentication")
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(auth_btn(cx, SshAuthMethod::Password, "Password"))
                                .child(auth_btn(cx, SshAuthMethod::PrivateKey, "Private key"))
                                .child(auth_btn(cx, SshAuthMethod::SshAgent, "SSH Agent")),
                        )
                        .when(auth_method == SshAuthMethod::Password, |e| {
                            e.child("Password (Keyring/Vault)")
                                .child(Input::new(&modal.read(cx).password))
                        })
                        .when(auth_method == SshAuthMethod::PrivateKey, |e| {
                            e.child("Private key path")
                                .child(Input::new(&modal.read(cx).key_path))
                                .child("Passphrase (Keyring/Vault)")
                                .child(Input::new(&modal.read(cx).passphrase))
                        })
                })
                .when(protocol == ProfileProtocol::Serial, |el| {
                    el.child(field_label("Serial port", errors.serial_port.as_deref()))
                        .child(Input::new(&modal.read(cx).serial_port))
                        .child(field_label("Baud rate", errors.baud_rate.as_deref()))
                        .child(Input::new(&modal.read(cx).baud))
                })
                .when(protocol == ProfileProtocol::LocalShell, |el| {
                    el.child("Shell executable (empty = default)")
                        .child(Input::new(&modal.read(cx).shell_path))
                        .child("Working directory (optional)")
                        .child(Input::new(&modal.read(cx).work_dir))
                })
                .when(errors.general.is_some(), |el| {
                    el.child(
                        div()
                            .text_color(rgb(0xff8888))
                            .child(errors.general.clone().unwrap_or_default()),
                    )
                })
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .mt_2()
                        .child(
                            div()
                                .id("profile-modal-save")
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .bg(primary_bg)
                                .text_color(primary_fg)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.profile_modal
                                        .update(cx, |ui, _| ui.save_pending = true);
                                    cx.notify();
                                }))
                                .child("Save"),
                        )
                        .child(
                            div()
                                .id("profile-modal-cancel")
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.profile_modal
                                        .update(cx, |ui, _| ui.cancel_pending = true);
                                    cx.notify();
                                }))
                                .child("Cancel"),
                        ),
                ),
            cx,
        ))
    }
}

impl Focusable for ProfileModalUi {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn set_input(
    input: &Entity<InputState>,
    value: &str,
    window: &mut Window,
    cx: &mut Context<ProfileModalUi>,
) {
    input.update(cx, |state, cx| {
        state.set_value(value.to_string(), window, cx);
    });
}

fn field_label(label: &'static str, err: Option<&str>) -> impl IntoElement {
    if let Some(e) = err {
        div()
            .child(format!("{label}: {e}"))
            .text_color(rgb(0xff8888))
    } else {
        div().child(label)
    }
}

fn proto_btn(
    cx: &mut Context<crate::gui::AppState>,
    modal: &Entity<ProfileModalUi>,
    protocol: ProfileProtocol,
    label: &'static str,
    edit_mode: bool,
    active_protocol: ProfileProtocol,
) -> impl IntoElement {
    let active = active_protocol == protocol;
    div()
        .id(label)
        .cursor_pointer()
        .px_2()
        .py_1()
        .when(edit_mode, |el| el.opacity(0.5))
        .when(active, |el| {
            el.bg(cx.theme().accent)
                .text_color(cx.theme().accent_foreground)
        })
        .when(!edit_mode, |el| {
            el.on_click(cx.listener(move |this, _, _, cx| {
                this.profile_modal.update(cx, |modal, cx| {
                    if let Some(form) = modal.form.as_mut() {
                        form.set_protocol(protocol);
                    }
                    cx.notify();
                });
                cx.notify();
            }))
        })
        .child(label)
}

fn auth_btn(
    cx: &mut Context<crate::gui::AppState>,
    method: SshAuthMethod,
    label: &'static str,
) -> impl IntoElement {
    div()
        .id(label)
        .cursor_pointer()
        .px_2()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.profile_modal.update(cx, |modal, cx| {
                if let Some(form) = modal.form.as_mut() {
                    form.fields.auth_method = method;
                }
                cx.notify();
            });
            cx.notify();
        }))
        .child(label)
}

fn render_delete_confirm(
    delete: &DeleteProfileConfirm,
    cx: &mut Context<crate::gui::AppState>,
) -> impl IntoElement {
    let (card_bg, card_border, card_fg) = modal_card_surface(cx);
    let (primary_bg, primary_fg) = primary_button_surface(cx);
    unified_modal_root(
        div()
            .id("delete-profile-modal")
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(400.))
            .bg(card_bg)
            .border_1()
            .border_color(card_border)
            .text_color(card_fg)
            .child("Delete profile?")
            .child(format!(
                "Remove \"{}\" from the profile store? This cannot be undone.",
                delete.profile_name
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("delete-profile-confirm")
                            .cursor_pointer()
                            .px_2()
                            .py_1()
                            .bg(primary_bg)
                            .text_color(primary_fg)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.profile_modal
                                    .update(cx, |ui, _| ui.delete_confirm_pending = true);
                                cx.notify();
                            }))
                            .child("Delete"),
                    )
                    .child(
                        div()
                            .id("delete-profile-cancel")
                            .cursor_pointer()
                            .px_2()
                            .py_1()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.profile_modal
                                    .update(cx, |ui, _| ui.delete_cancel_pending = true);
                                cx.notify();
                            }))
                            .child("Cancel"),
                    ),
            ),
        cx,
    )
}
