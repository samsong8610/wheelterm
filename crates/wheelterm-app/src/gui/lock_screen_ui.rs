//! Full-screen lock overlay with master password field.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, Context, Entity, Window};

use super::ui_theme::{modal_card_surface, modal_scrim, primary_button_surface};

pub struct LockScreenUi {
    pub password_input: Entity<InputState>,
    pub error_message: String,
    pub submit_pending: bool,
    /// When true, show that lock does not re-encrypt a local vault (keyring-only mode).
    pub keyring_only: bool,
}

impl LockScreenUi {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            password_input: cx.new(|cx| InputState::new(window, cx).masked(true)),
            error_message: String::new(),
            submit_pending: false,
            keyring_only: false,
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
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let err = self.error_message.clone();
        let keyring_only = self.keyring_only;
        let theme = cx.theme();
        let (card_bg, card_border, card_fg) = modal_card_surface(cx);
        let (primary_bg, primary_fg) = primary_button_surface(cx);
        div()
            .absolute()
            .inset_0()
            .child(modal_scrim(cx))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(
                        div()
                            .id("lock-screen-modal")
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .w(px(360.))
                            .bg(card_bg)
                            .border_1()
                            .border_color(card_border)
                            .rounded(px(8.))
                            .text_color(card_fg)
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .child(if keyring_only {
                                        "WheelTerm Locked (Keyring Only)"
                                    } else {
                                        "WheelTerm Locked"
                                    }),
                            )
                            .when(keyring_only, |el| {
                                el.child(
                                    div()
                                        .text_color(theme.muted_foreground)
                                        .text_size(px(13.))
                                        .child(
                                            "No local encrypted vault; lock hides the UI while secrets stay in the system keyring.",
                                        ),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .when(!keyring_only, |el| {
                                        el.child(div().child("Master password"))
                                            .child(Input::new(&self.password_input).mask_toggle())
                                    })
                                    .when(!err.is_empty(), |el| {
                                        el.child(div().text_color(theme.danger).child(err))
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .w_full()
                                    .items_center()
                                    .justify_end()
                                    .child(
                                        div()
                                            .id("unlock-submit")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_2()
                                            .rounded(px(4.))
                                            .bg(primary_bg)
                                            .text_color(primary_fg)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.submit_pending = true;
                                                cx.notify();
                                            }))
                                            .child("Unlock (Enter)"),
                                    ),
                            ),
                    ),
            )
    }
}
