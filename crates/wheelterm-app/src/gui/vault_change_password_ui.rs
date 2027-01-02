//! Modal flow to change encrypted vault master password.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, Context, Entity, Window};

use super::ui_theme::{modal_card_surface, modal_scrim, primary_button_surface};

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
            current_input: cx.new(|cx| InputState::new(window, cx).masked(true)),
            new_input: cx.new(|cx| InputState::new(window, cx).masked(true)),
            confirm_input: cx.new(|cx| InputState::new(window, cx).masked(true)),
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
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if !self.open {
            return None;
        }
        let err = self.error_message.clone();
        let theme = cx.theme();
        let (card_bg, card_border, card_fg) = modal_card_surface(cx);
        let (primary_bg, primary_fg) = primary_button_surface(cx);
        Some(
            div().absolute().inset_0().child(modal_scrim(cx)).child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("vault-change-modal")
                            .w(px(400.))
                            .p_4()
                            .bg(card_bg)
                            .border_1()
                            .border_color(card_border)
                            .rounded(px(8.))
                            .text_color(card_fg)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .child("Change Vault Master Password"),
                            )
                            .child(div().child("Current master password"))
                            .child(Input::new(&self.current_input).mask_toggle())
                            .child(div().child("New master password (min. 8 characters)"))
                            .child(Input::new(&self.new_input).mask_toggle())
                            .child(div().child("Confirm new master password"))
                            .child(Input::new(&self.confirm_input).mask_toggle())
                            .when(!err.is_empty(), |el| {
                                el.child(div().text_color(theme.danger).child(err))
                            })
                            .child(
                                div()
                                    .flex()
                                    .w_full()
                                    .items_center()
                                    .justify_end()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("vault-change-submit")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .rounded(px(4.))
                                            .bg(primary_bg)
                                            .text_color(primary_fg)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.submit_pending = true;
                                                cx.notify();
                                            }))
                                            .child("Save"),
                                    )
                                    .child(
                                        div()
                                            .id("vault-change-cancel")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_1()
                                            .text_color(theme.muted_foreground)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.cancel_pending = true;
                                                cx.notify();
                                            }))
                                            .child("Cancel"),
                                    ),
                            ),
                    ),
            ),
        )
    }
}
