//! First-run vault master password setup overlay.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, Context, Entity, Window};

use super::ui_theme::{
    modal_card_surface, modal_scrim, primary_button_surface, secondary_button_surface,
};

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
            password_input: cx.new(|cx| InputState::new(window, cx).masked(true)),
            confirm_input: cx.new(|cx| InputState::new(window, cx).masked(true)),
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
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let err = self.error_message.clone();
        let theme = cx.theme();
        let (card_bg, card_border, card_fg) = modal_card_surface(cx);
        let (primary_bg, primary_fg) = primary_button_surface(cx);
        let (secondary_border, secondary_fg) = secondary_button_surface(cx);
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
                            .id("vault-setup-modal")
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .w(px(400.))
                            .bg(card_bg)
                            .border_1()
                            .border_color(card_border)
                            .rounded(px(8.))
                            .text_color(card_fg)
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .child("Initialize Vault Master Password"),
                            )
                            .child(
                                div()
                                    .text_color(theme.muted_foreground)
                                    .text_size(px(13.))
                                    .child(
                                        "Encrypt portable secrets on disk. Choose a master password (min. 8 characters).",
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(div().child("Master password"))
                                    .child(Input::new(&self.password_input).mask_toggle())
                                    .child(div().child("Confirm master password"))
                                    .child(Input::new(&self.confirm_input).mask_toggle())
                                    .when(!err.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_color(theme.danger)
                                                .child(err),
                                        )
                                    }),
                            )
                            // Footer stays left-aligned (not `justify_end`) so E2E-06 vault-skip
                            // click ratios (~53.5% × 67.6% client) keep hitting "Use System Keyring Only".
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
                                            .rounded(px(4.))
                                            .bg(primary_bg)
                                            .text_color(primary_fg)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.submit_pending = true;
                                                cx.notify();
                                            }))
                                            .child("Create Vault"),
                                    )
                                    .child(
                                        div()
                                            .id("vault-setup-skip")
                                            .cursor_pointer()
                                            .px_3()
                                            .py_2()
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(secondary_border)
                                            .text_color(secondary_fg)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.skip_keyring_pending = true;
                                                cx.notify();
                                            }))
                                            .child("Use System Keyring Only"),
                                    ),
                            ),
                    ),
            )
    }
}
