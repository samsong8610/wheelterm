//! Unified profile create/edit modal (SSH / Serial / Local Shell).

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, App, Context, Entity, FocusHandle, Focusable, Window};

use crate::vm::{
    profile_modal_total_height_px, DeleteProfileConfirm, ProfileFormIntent, ProfileProtocol,
    SshAuthMethod, UnifiedProfileFormState, PROFILE_MODAL_SCROLL_MAX_HEIGHT_PX,
    PROFILE_MODAL_WIDTH_PX,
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
    pub delete_profile_pending: bool,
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
            password: cx.new(|cx| InputState::new(window, cx).masked(true)),
            key_path: cx.new(|cx| InputState::new(window, cx)),
            passphrase: cx.new(|cx| InputState::new(window, cx).masked(true)),
            proxy_jump: cx.new(|cx| InputState::new(window, cx)),
            serial_port: cx.new(|cx| InputState::new(window, cx)),
            baud: cx.new(|cx| InputState::new(window, cx)),
            shell_path: cx.new(|cx| InputState::new(window, cx)),
            work_dir: cx.new(|cx| InputState::new(window, cx)),
            save_pending: false,
            cancel_pending: false,
            delete_profile_pending: false,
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
        let (
            focus,
            name,
            group,
            host,
            port,
            user,
            password,
            key_path,
            passphrase,
            proxy_jump,
            serial_port,
            baud,
            shell_path,
            work_dir,
        ) = {
            let ui = modal.read(cx);
            (
                ui.focus.clone(),
                ui.name.clone(),
                ui.group.clone(),
                ui.host.clone(),
                ui.port.clone(),
                ui.user.clone(),
                ui.password.clone(),
                ui.key_path.clone(),
                ui.passphrase.clone(),
                ui.proxy_jump.clone(),
                ui.serial_port.clone(),
                ui.baud.clone(),
                ui.shell_path.clone(),
                ui.work_dir.clone(),
            )
        };

        let scroll_body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(two_column_row(
                labeled_input("Name", errors.name.as_deref(), &name),
                labeled_input("Group (optional)", None, &group),
            ))
            .child(div().child("Protocol"))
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
                el.child(two_column_row(
                    labeled_input("Host", errors.host.as_deref(), &host),
                    labeled_input("Port", errors.port.as_deref(), &port),
                ))
                .child(two_column_row(
                    labeled_input("Username", errors.username.as_deref(), &user),
                    labeled_input("ProxyJump (optional)", None, &proxy_jump),
                ))
                .child(div().child("Authentication"))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(auth_btn(cx, SshAuthMethod::Password, "Password"))
                        .child(auth_btn(cx, SshAuthMethod::PrivateKey, "Private key"))
                        .child(auth_btn(cx, SshAuthMethod::SshAgent, "SSH Agent")),
                )
                .when(auth_method == SshAuthMethod::Password, |e| {
                    e.child(labeled_secret_input(
                        "Password (Keyring/Vault)",
                        None,
                        &password,
                    ))
                })
                .when(auth_method == SshAuthMethod::PrivateKey, |e| {
                    e.child(labeled_input("Private key path", None, &key_path))
                        .child(labeled_secret_input(
                            "Passphrase (Keyring/Vault)",
                            None,
                            &passphrase,
                        ))
                })
            })
            .when(protocol == ProfileProtocol::Serial, |el| {
                el.child(two_column_row(
                    labeled_input("Serial port", errors.serial_port.as_deref(), &serial_port),
                    labeled_input("Baud rate", errors.baud_rate.as_deref(), &baud),
                ))
            })
            .when(protocol == ProfileProtocol::LocalShell, |el| {
                el.child(two_column_row(
                    labeled_input("Shell executable (empty = default)", None, &shell_path),
                    labeled_input("Working directory (optional)", None, &work_dir),
                ))
            })
            .when(errors.general.is_some(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xff8888))
                        .child(errors.general.clone().unwrap_or_default()),
                )
            });

        let save_cancel_group = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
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
            );

        let footer = if edit_mode {
            div()
                .flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .id("profile-modal-delete")
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .text_color(rgb(0xff8888))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.profile_modal
                                .update(cx, |ui, _| ui.delete_profile_pending = true);
                            cx.notify();
                        }))
                        .child("Delete"),
                )
                .child(save_cancel_group)
        } else {
            div()
                .flex()
                .w_full()
                .items_center()
                .justify_end()
                .child(save_cancel_group)
        };

        Some(unified_modal_root(
            div()
                .id("profile-modal")
                .flex()
                .flex_col()
                .w(px(PROFILE_MODAL_WIDTH_PX))
                .max_h(px(profile_modal_total_height_px()))
                .bg(card_bg)
                .border_1()
                .border_color(card_border)
                .text_color(card_fg)
                .text_size(px(13.))
                .track_focus(&focus)
                .child(
                    div()
                        .flex_shrink_0()
                        .px_4()
                        .pt_4()
                        .pb_2()
                        .text_size(px(15.))
                        .child(title),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .min_h(px(0.))
                        .max_h(px(PROFILE_MODAL_SCROLL_MAX_HEIGHT_PX))
                        .overflow_y_scrollbar()
                        .px_4()
                        .pb_2()
                        .child(scroll_body),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(card_border)
                        .px_4()
                        .py_3()
                        .child(footer),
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

fn labeled_input(
    label: &'static str,
    err: Option<&str>,
    input: &Entity<InputState>,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap_1()
        .child(field_label(label, err))
        .child(Input::new(input))
}

fn labeled_secret_input(
    label: &'static str,
    err: Option<&str>,
    input: &Entity<InputState>,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap_1()
        .child(field_label(label, err))
        .child(Input::new(input).mask_toggle())
}

fn two_column_row(left: impl IntoElement, right: impl IntoElement) -> impl IntoElement {
    div().flex().gap_3().w_full().child(left).child(right)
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
                    .w_full()
                    .items_center()
                    .justify_end()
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
