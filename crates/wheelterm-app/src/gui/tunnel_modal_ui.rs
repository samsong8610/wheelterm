//! New tunnel modal (-L / -R / -D).

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, App, Context, Entity, FocusHandle, Focusable, Window};

use crate::vm::{TunnelFormModal, TunnelKindDraft};

use super::ui_theme::{modal_card_surface, primary_button_surface, unified_modal_root};

pub struct TunnelModalUi {
    focus: FocusHandle,
    pub modal: Option<TunnelFormModal>,
    bind_host: Entity<InputState>,
    bind_port: Entity<InputState>,
    target_host: Entity<InputState>,
    target_port: Entity<InputState>,
    pub save_pending: bool,
    pub cancel_pending: bool,
}

impl TunnelModalUi {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            modal: None,
            bind_host: cx.new(|cx| InputState::new(window, cx)),
            bind_port: cx.new(|cx| InputState::new(window, cx)),
            target_host: cx.new(|cx| InputState::new(window, cx)),
            target_port: cx.new(|cx| InputState::new(window, cx)),
            save_pending: false,
            cancel_pending: false,
        }
    }

    pub fn open(&mut self, modal: TunnelFormModal, window: &mut Window, cx: &mut Context<Self>) {
        let f = &modal.fields;
        self.bind_host.update(cx, |s, cx| {
            s.set_value(f.bind_host.clone(), window, cx);
        });
        self.bind_port.update(cx, |s, cx| {
            s.set_value(f.bind_port.clone(), window, cx);
        });
        self.target_host.update(cx, |s, cx| {
            s.set_value(f.target_host.clone(), window, cx);
        });
        self.target_port.update(cx, |s, cx| {
            s.set_value(f.target_port.clone(), window, cx);
        });
        self.modal = Some(modal);
        cx.notify();
    }

    pub fn sync_from_inputs(&mut self, cx: &App) {
        let Some(modal) = self.modal.as_mut() else {
            return;
        };
        modal.fields.bind_host = self.bind_host.read(cx).value().to_string();
        modal.fields.bind_port = self.bind_port.read(cx).value().to_string();
        modal.fields.target_host = self.target_host.read(cx).value().to_string();
        modal.fields.target_port = self.target_port.read(cx).value().to_string();
    }

    pub fn render_overlay(
        tunnel: &Entity<TunnelModalUi>,
        cx: &mut Context<crate::gui::AppState>,
    ) -> Option<impl IntoElement> {
        let modal = tunnel
            .read(cx)
            .modal
            .as_ref()
            .filter(|m| m.visible)?
            .clone();
        let (card_bg, card_border, card_fg) = modal_card_surface(cx);
        let (primary_bg, primary_fg) = primary_button_surface(cx);
        let kind = modal.fields.kind;
        let errors = modal.errors;
        Some(unified_modal_root(
            div()
                .id("tunnel-modal")
                .p_4()
                .flex()
                .flex_col()
                .gap_2()
                .w(px(440.))
                .bg(card_bg)
                .border_1()
                .border_color(card_border)
                .text_color(card_fg)
                .text_size(px(13.))
                .track_focus(&tunnel.read(cx).focus)
                .child("New tunnel")
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(kind_btn(cx, TunnelKindDraft::Local, "-L (local)", kind))
                        .child(kind_btn(cx, TunnelKindDraft::Remote, "-R (remote)", kind))
                        .child(kind_btn(cx, TunnelKindDraft::Dynamic, "-D (SOCKS)", kind)),
                )
                .child("Bind address")
                .child(Input::new(&tunnel.read(cx).bind_host))
                .child(field_err("Bind port", errors.bind_port.as_deref()))
                .child(Input::new(&tunnel.read(cx).bind_port))
                .when(kind != TunnelKindDraft::Dynamic, |el| {
                    el.child(field_err("Target host", errors.target_host.as_deref()))
                        .child(Input::new(&tunnel.read(cx).target_host))
                        .child(field_err("Target port", errors.target_port.as_deref()))
                        .child(Input::new(&tunnel.read(cx).target_port))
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
                                .id("tunnel-modal-add")
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .bg(primary_bg)
                                .text_color(primary_fg)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tunnel_modal.update(cx, |ui, _| ui.save_pending = true);
                                    cx.notify();
                                }))
                                .child("Start tunnel"),
                        )
                        .child(
                            div()
                                .id("tunnel-modal-cancel")
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tunnel_modal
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

impl Focusable for TunnelModalUi {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn field_err(label: &'static str, err: Option<&str>) -> impl IntoElement {
    if let Some(e) = err {
        div()
            .text_color(rgb(0xff8888))
            .child(format!("{label}: {e}"))
    } else {
        div().child(label)
    }
}

fn kind_btn(
    cx: &mut Context<crate::gui::AppState>,
    kind: TunnelKindDraft,
    label: &'static str,
    active_kind: TunnelKindDraft,
) -> impl IntoElement {
    let active = kind == active_kind;
    div()
        .id(label)
        .cursor_pointer()
        .px_2()
        .py_1()
        .when(active, |el| {
            el.bg(cx.theme().accent)
                .text_color(cx.theme().accent_foreground)
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.tunnel_modal.update(cx, |ui, cx| {
                if let Some(m) = ui.modal.as_mut() {
                    m.fields.kind = kind;
                }
                cx.notify();
            });
            cx.notify();
        }))
        .child(label)
}
