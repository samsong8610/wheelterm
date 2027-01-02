//! Security / paste confirmation overlays (state from view-models).

use gpui_kit::prelude::*;
use gpui_kit::{div, px, Context};

use crate::vm::{HostKeyModal, PasteConfirmView};

use super::ui_theme::{modal_card_surface, primary_button_surface, unified_modal_root};

pub struct ModalLayer {
    pub host_key: HostKeyModal,
    pub paste: PasteConfirmView,
    pub host_approve_pending: bool,
    pub paste_confirm_pending: bool,
    pub paste_cancel_pending: bool,
}

impl Default for ModalLayer {
    fn default() -> Self {
        Self {
            host_key: HostKeyModal::None,
            paste: PasteConfirmView::Hidden,
            host_approve_pending: false,
            paste_confirm_pending: false,
            paste_cancel_pending: false,
        }
    }
}

impl ModalLayer {
    pub fn render_host_key(
        &self,
        cx: &mut Context<crate::gui::AppState>,
    ) -> Option<impl IntoElement> {
        match &self.host_key {
            HostKeyModal::Unknown {
                host,
                port,
                fingerprint_sha256,
            } => {
                let (card_bg, card_border, card_fg) = modal_card_surface(cx);
                let (primary_bg, primary_fg) = primary_button_surface(cx);
                Some(unified_modal_root(
                    div()
                        .id("host-key-unknown")
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .w(px(440.))
                        .bg(card_bg)
                        .border_1()
                        .border_color(card_border)
                        .text_color(card_fg)
                        .child("Unknown SSH host")
                        .child(format!("{host}:{port}"))
                        .child(format!("SHA256:{fingerprint_sha256}"))
                        .child("Trust this host and continue?")
                        .child(
                            div()
                                .flex()
                                .w_full()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .child(approve_btn(
                                    cx,
                                    "host-trust",
                                    true,
                                    "Trust and connect",
                                    primary_bg,
                                    primary_fg,
                                ))
                                .child(approve_btn(
                                    cx,
                                    "host-cancel",
                                    false,
                                    "Cancel",
                                    card_border,
                                    card_fg,
                                )),
                        ),
                    cx,
                ))
            }
            HostKeyModal::KeyChanged { host, port, .. } => {
                let (card_bg, card_border, card_fg) = modal_card_surface(cx);
                Some(unified_modal_root(
                    div()
                        .id("host-key-changed")
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .w(px(440.))
                        .bg(card_bg)
                        .border_1()
                        .border_color(card_border)
                        .text_color(card_fg)
                        .child("SECURITY: Host key changed")
                        .child(format!("Connection to {host}:{port} is blocked."))
                        .child("Remove the old known_hosts entry before reconnecting.")
                        .child(
                            div().flex().w_full().items_center().justify_end().child(
                                div()
                                    .id("host-dismiss")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modals.host_key = HostKeyModal::None;
                                        cx.notify();
                                    }))
                                    .child("Dismiss"),
                            ),
                        ),
                    cx,
                ))
            }
            HostKeyModal::None => None,
        }
    }

    pub fn render_paste(&self, cx: &mut Context<crate::gui::AppState>) -> Option<impl IntoElement> {
        match &self.paste {
            PasteConfirmView::Pending {
                line_count,
                preview_lines,
                ..
            } => {
                let (card_bg, card_border, card_fg) = modal_card_surface(cx);
                let (primary_bg, primary_fg) = primary_button_surface(cx);
                Some(unified_modal_root(
                    div()
                        .id("paste-confirm")
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .w(px(480.))
                        .bg(card_bg)
                        .border_1()
                        .border_color(card_border)
                        .text_color(card_fg)
                        .child(format!("Paste {line_count} lines?"))
                        .children(
                            preview_lines
                                .iter()
                                .map(|l| div().text_color(card_fg.opacity(0.75)).child(l.clone())),
                        )
                        .child(
                            div()
                                .flex()
                                .w_full()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .child(
                                    div()
                                        .id("paste-ok")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .bg(primary_bg)
                                        .text_color(primary_fg)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.modals.paste_confirm_pending = true;
                                            cx.notify();
                                        }))
                                        .child("Paste"),
                                )
                                .child(
                                    div()
                                        .id("paste-cancel")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.modals.paste_cancel_pending = true;
                                            cx.notify();
                                        }))
                                        .child("Cancel"),
                                ),
                        ),
                    cx,
                ))
            }
            PasteConfirmView::Hidden => None,
        }
    }
}

fn approve_btn(
    cx: &mut Context<crate::gui::AppState>,
    id: &'static str,
    approve: bool,
    label: &'static str,
    bg: gpui_kit::Hsla,
    fg: gpui_kit::Hsla,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .px_2()
        .py_1()
        .bg(bg)
        .text_color(fg)
        .on_click(cx.listener(move |this, _, _, cx| {
            if approve {
                this.modals.host_approve_pending = true;
            } else {
                this.modals.host_key = HostKeyModal::None;
            }
            cx.notify();
        }))
        .child(label)
}
