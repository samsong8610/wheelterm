//! First-run vault master password setup overlay.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, Context, Entity, Window};

pub struct VaultSetupUi {
    pub password_input: Entity<InputState>,
    pub confirm_input: Entity<InputState>,
    pub error_message: String,
    pub submit_pending: bool,
    pub skip_keyring_pending: bool,
}

impl VaultSetupUi {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            password_input: cx.new(|cx| InputState::new(window, cx)),
            confirm_input: cx.new(|cx| InputState::new(window, cx)),
            error_message: String::new(),
            submit_pending: false,
            skip_keyring_pending: false,
        }
    }

    pub fn take_passwords(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (String, String) {
        let password = self.password_input.read(cx).value().to_string();
        let confirm = self.confirm_input.read(cx).value().to_string();
        self.password_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.confirm_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        (password, confirm)
    }

    pub fn render_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let err = self.error_message.clone();
        div()
            .absolute()
            .size_full()
            .bg(rgb(0x0a0a0a))
            .opacity(0.96)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                div()
                    .text_color(rgb(0xffffff))
                    .text_size(px(18.))
                    .child("初始化本地保险库主密码"),
            )
            .child(
                div()
                    .text_color(rgb(0xaaaaaa))
                    .text_size(px(13.))
                    .child("用于加密 portable 密钥；请自设主密码（至少 8 位）"),
            )
            .child(
                div()
                    .w(px(340.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_color(rgb(0xcccccc)).child("主密码"))
                    .child(Input::new(&self.password_input))
                    .child(div().text_color(rgb(0xcccccc)).child("确认主密码"))
                    .child(Input::new(&self.confirm_input))
                    .when(!err.is_empty(), |el| {
                        el.child(div().text_color(rgb(0xff6666)).child(err))
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("vault-setup-submit")
                            .cursor_pointer()
                            .px_3()
                            .py_2()
                            .bg(rgb(0x3d5a80))
                            .text_color(rgb(0xffffff))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.submit_pending = true;
                                cx.notify();
                            }))
                            .child("创建保险库"),
                    )
                    .child(
                        div()
                            .id("vault-setup-skip")
                            .cursor_pointer()
                            .px_3()
                            .py_2()
                            .border_1()
                            .border_color(rgb(0x666666))
                            .text_color(rgb(0xcccccc))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.skip_keyring_pending = true;
                                cx.notify();
                            }))
                            .child("暂不启用（仅系统 Keyring）"),
                    ),
            )
    }
}
