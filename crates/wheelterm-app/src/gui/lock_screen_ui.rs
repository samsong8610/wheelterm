//! Full-screen lock overlay with master password field.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, Context, Entity, Window};

pub struct LockScreenUi {
    pub password_input: Entity<InputState>,
    pub error_message: String,
    pub submit_pending: bool,
}

impl LockScreenUi {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            password_input: cx.new(|cx| InputState::new(window, cx)),
            error_message: String::new(),
            submit_pending: false,
        }
    }

    pub fn take_password(&mut self, window: &mut Window, cx: &mut Context<Self>) -> String {
        let value = self.password_input.read(cx).value().to_string();
        self.password_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        value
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
            .opacity(0.94)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                div()
                    .text_color(rgb(0xffffff))
                    .text_size(px(18.))
                    .child("WheelTerm 已锁定"),
            )
            .child(
                div()
                    .w(px(320.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_color(rgb(0xcccccc)).child("主密码"))
                    .child(Input::new(&self.password_input))
                    .when(!err.is_empty(), |el| {
                        el.child(div().text_color(rgb(0xff6666)).child(err))
                    }),
            )
            .child(
                div()
                    .id("unlock-submit")
                    .cursor_pointer()
                    .px_3()
                    .py_2()
                    .bg(rgb(0x3d5a80))
                    .text_color(rgb(0xffffff))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.submit_pending = true;
                        cx.notify();
                    }))
                    .child("解锁 (Enter)"),
            )
    }
}
