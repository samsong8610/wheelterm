//! Modal flow to change encrypted vault master password.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, Context, Entity, Window};

pub struct VaultChangePasswordUi {
    pub open: bool,
    pub current_input: Entity<InputState>,
    pub new_input: Entity<InputState>,
    pub confirm_input: Entity<InputState>,
    pub error_message: String,
    pub submit_pending: bool,
    pub cancel_pending: bool,
}

impl VaultChangePasswordUi {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            current_input: cx.new(|cx| InputState::new(window, cx)),
            new_input: cx.new(|cx| InputState::new(window, cx)),
            confirm_input: cx.new(|cx| InputState::new(window, cx)),
            error_message: String::new(),
            submit_pending: false,
            cancel_pending: false,
        }
    }

    pub fn open_modal(&mut self) {
        self.open = true;
        self.error_message.clear();
        self.submit_pending = false;
        self.cancel_pending = false;
    }

    pub fn close_modal(&mut self) {
        self.open = false;
        self.error_message.clear();
        self.submit_pending = false;
        self.cancel_pending = false;
    }

    pub fn take_fields(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (String, String, String) {
        let current = self.current_input.read(cx).value().to_string();
        let new_pw = self.new_input.read(cx).value().to_string();
        let confirm = self.confirm_input.read(cx).value().to_string();
        for input in [&self.current_input, &self.new_input, &self.confirm_input] {
            input.update(cx, |input, cx| {
                input.set_value("", window, cx);
            });
        }
        (current, new_pw, confirm)
    }

    pub fn render_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if !self.open {
            return None;
        }
        let err = self.error_message.clone();
        Some(
            div()
                .absolute()
                .size_full()
                .bg(rgb(0x000000))
                .opacity(0.7)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(380.))
                        .p_4()
                        .bg(rgb(0x2d2d30))
                        .border_1()
                        .border_color(rgb(0x555555))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_color(rgb(0xffffff))
                                .text_size(px(16.))
                                .child("修改保险库主密码"),
                        )
                        .child(div().text_color(rgb(0xcccccc)).child("当前主密码"))
                        .child(Input::new(&self.current_input))
                        .child(
                            div()
                                .text_color(rgb(0xcccccc))
                                .child("新主密码（至少 8 位）"),
                        )
                        .child(Input::new(&self.new_input))
                        .child(div().text_color(rgb(0xcccccc)).child("确认新主密码"))
                        .child(Input::new(&self.confirm_input))
                        .when(!err.is_empty(), |el| {
                            el.child(div().text_color(rgb(0xff6666)).child(err))
                        })
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .id("vault-change-submit")
                                        .cursor_pointer()
                                        .px_3()
                                        .py_1()
                                        .bg(rgb(0x3d5a80))
                                        .text_color(rgb(0xffffff))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.submit_pending = true;
                                            cx.notify();
                                        }))
                                        .child("保存"),
                                )
                                .child(
                                    div()
                                        .id("vault-change-cancel")
                                        .cursor_pointer()
                                        .px_3()
                                        .py_1()
                                        .text_color(rgb(0xaaaaaa))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cancel_pending = true;
                                            cx.notify();
                                        }))
                                        .child("取消"),
                                ),
                        ),
                ),
        )
    }
}
