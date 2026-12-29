//! Security / paste confirmation overlays (state from view-models).

use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, Context, Window};

use crate::vm::{HostKeyModal, PasteConfirmView};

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
            } => Some(
                div()
                    .id("host-key-unknown")
                    .absolute()
                    .top(px(80.))
                    .left(px(120.))
                    .p_4()
                    .bg(rgb(0x2d2d30))
                    .border_1()
                    .border_color(rgb(0x555555))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child("Unknown SSH host")
                    .child(format!("{host}:{port}"))
                    .child(format!("SHA256:{fingerprint_sha256}"))
                    .child("Trust this host and continue?")
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(approve_btn(cx, "host-trust", true, "Trust and connect"))
                            .child(approve_btn(cx, "host-cancel", false, "Cancel")),
                    ),
            ),
            HostKeyModal::KeyChanged { host, port, .. } => Some(
                div()
                    .id("host-key-changed")
                    .absolute()
                    .top(px(80.))
                    .left(px(120.))
                    .p_4()
                    .bg(rgb(0x2d2d30))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child("SECURITY: Host key changed")
                    .child(format!("Connection to {host}:{port} is blocked."))
                    .child("Remove the old known_hosts entry before reconnecting.")
                    .child(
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
            HostKeyModal::None => None,
        }
    }

    pub fn render_paste(&self, cx: &mut Context<crate::gui::AppState>) -> Option<impl IntoElement> {
        match &self.paste {
            PasteConfirmView::Pending {
                line_count,
                preview_lines,
                ..
            } => Some(
                div()
                    .id("paste-confirm")
                    .absolute()
                    .top(px(80.))
                    .left(px(120.))
                    .p_4()
                    .bg(rgb(0x2d2d30))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(format!("Paste {line_count} lines?"))
                    .children(
                        preview_lines
                            .iter()
                            .map(|l| div().text_color(rgb(0xaaaaaa)).child(l.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .id("paste-ok")
                                    .cursor_pointer()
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
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.modals.paste_cancel_pending = true;
                                        cx.notify();
                                    }))
                                    .child("Cancel"),
                            ),
                    ),
            ),
            PasteConfirmView::Hidden => None,
        }
    }
}

fn approve_btn(
    cx: &mut Context<crate::gui::AppState>,
    id: &'static str,
    approve: bool,
    label: &'static str,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .px_2()
        .py_1()
        .bg(rgb(0x3a3d41))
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
