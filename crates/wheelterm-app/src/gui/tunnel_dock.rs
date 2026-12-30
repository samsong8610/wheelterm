//! Tunnel management side panel wired to bridge commands.

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, App, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    MouseButton, Window,
};

use super::ui_theme::panel_surface;
use wheelterm_core::{ProfileId, TunnelRule};

use crate::vm::{NewTunnelDraft, TunnelKindDraft, TunnelPanelModel};

#[derive(Debug, Clone)]
pub enum TunnelPanelAction {
    Open(NewTunnelDraft),
    Close(TunnelRule),
    Refresh,
}

pub struct TunnelDockPanel {
    focus: FocusHandle,
    pub profile_id: Option<ProfileId>,
    pub model: TunnelPanelModel,
    bind_port: Entity<InputState>,
    target_host: Entity<InputState>,
    target_port: Entity<InputState>,
    pub kind: TunnelKindDraft,
    pub pending: Option<TunnelPanelAction>,
    pub pending_context: Option<(usize, f32, f32)>,
}

impl TunnelDockPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            profile_id: None,
            model: TunnelPanelModel::default(),
            bind_port: cx.new(|cx| InputState::new(window, cx)),
            target_host: cx.new(|cx| InputState::new(window, cx)),
            target_port: cx.new(|cx| InputState::new(window, cx)),
            kind: TunnelKindDraft::Local,
            pending: None,
            pending_context: None,
        }
    }

    pub fn take_context_request(&mut self) -> Option<(usize, f32, f32)> {
        self.pending_context.take()
    }

    pub fn set_profile(&mut self, profile_id: ProfileId) {
        self.profile_id = Some(profile_id);
    }

    pub fn sync_snapshots(&mut self, snapshots: &[wheelterm_core::TunnelSnapshot]) {
        self.model.sync_from_snapshots(snapshots);
    }

    pub fn take_action(&mut self) -> Option<TunnelPanelAction> {
        self.pending.take()
    }
}

impl BasePanel for TunnelDockPanel {
    fn panel_name(&self) -> &'static str {
        "tunnels"
    }
}

impl Panel for TunnelDockPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Tunnels"
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }
}

impl EventEmitter<PanelEvent> for TunnelDockPanel {}
impl Focusable for TunnelDockPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TunnelDockPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.model.rows.clone();
        let (bg, fg) = panel_surface(cx);
        div()
            .id("tunnel-panel")
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .text_size(px(12.))
            .track_focus(&self.focus)
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(kind_pick(cx, TunnelKindDraft::Local, "-L"))
                    .child(kind_pick(cx, TunnelKindDraft::Remote, "-R"))
                    .child(kind_pick(cx, TunnelKindDraft::Dynamic, "-D")),
            )
            .child("Bind port (127.0.0.1)")
            .child(Input::new(&self.bind_port))
            .when(self.kind != TunnelKindDraft::Dynamic, |el| {
                el.child("Target host")
                    .child(Input::new(&self.target_host))
                    .child("Target port")
                    .child(Input::new(&self.target_port))
            })
            .child(
                div()
                    .id("add-tunnel")
                    .cursor_pointer()
                    .py(px(2.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let draft = NewTunnelDraft {
                            kind: this.kind,
                            bind_port: this.bind_port.read(cx).value().parse().unwrap_or(0),
                            target_host: this.target_host.read(cx).value().to_string(),
                            target_port: this.target_port.read(cx).value().parse().unwrap_or(0),
                        };
                        this.pending = Some(TunnelPanelAction::Open(draft));
                        cx.notify();
                    }))
                    .child("Add tunnel"),
            )
            .child(
                div()
                    .id("refresh-tunnels")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pending = Some(TunnelPanelAction::Refresh);
                        cx.notify();
                    }))
                    .child("Refresh stats"),
            )
            .children(rows.into_iter().enumerate().map(|(idx, row)| {
                let rule_for_start = row.rule.clone();
                let rule_for_stop = row.rule.clone();
                let rule_for_delete = row.rule.clone();
                let summary = TunnelPanelModel::rule_summary(&row.rule);
                let label = TunnelPanelModel::rule_kind_label(&row.rule);
                let running = row.active;
                let addr = TunnelPanelModel::tunnel_address(&row.rule);
                div()
                    .id(format!("tunnel-row-{idx}"))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .border_1()
                    .border_color(cx.theme().border)
                    .on_mouse_down(MouseButton::Right, {
                        cx.listener(move |this, event: &gpui_kit::MouseDownEvent, _, cx| {
                            this.pending_context = Some((
                                idx,
                                f32::from(event.position.x),
                                f32::from(event.position.y),
                            ));
                            cx.notify();
                        })
                    })
                    .child(format!(
                        "{label} {summary} | conn={} ↑{} ↓{}",
                        row.connections, row.bytes_sent, row.bytes_received
                    ))
                    .child(div().text_color(cx.theme().muted_foreground).child(addr))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .id(format!("tunnel-start-{idx}"))
                                    .cursor_pointer()
                                    .when(!running, |el| {
                                        let rule_for_start = rule_for_start.clone();
                                        el.on_click(cx.listener(move |this, _, _, cx| {
                                            let draft = rule_to_draft(&rule_for_start);
                                            this.pending = Some(TunnelPanelAction::Open(draft));
                                            cx.notify();
                                        }))
                                    })
                                    .text_color(if running {
                                        cx.theme().muted_foreground
                                    } else {
                                        cx.theme().link
                                    })
                                    .child("Start"),
                            )
                            .child(
                                div()
                                    .id(format!("tunnel-stop-{idx}"))
                                    .cursor_pointer()
                                    .when(running, |el| {
                                        let rule_for_stop = rule_for_stop.clone();
                                        el.on_click(cx.listener(move |this, _, _, cx| {
                                            this.pending = Some(TunnelPanelAction::Close(
                                                rule_for_stop.clone(),
                                            ));
                                            cx.notify();
                                        }))
                                    })
                                    .text_color(if running {
                                        cx.theme().link
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .child("Stop"),
                            )
                            .child(
                                div()
                                    .id(format!("close-tunnel-{idx}"))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.pending = Some(TunnelPanelAction::Close(
                                            rule_for_delete.clone(),
                                        ));
                                        cx.notify();
                                    }))
                                    .child("Delete"),
                            ),
                    )
            }))
    }
}

fn rule_to_draft(rule: &TunnelRule) -> NewTunnelDraft {
    match rule {
        TunnelRule::Local(l) => NewTunnelDraft {
            kind: TunnelKindDraft::Local,
            bind_port: l.bind_port,
            target_host: l.target_host.clone(),
            target_port: l.target_port,
        },
        TunnelRule::Remote(r) => NewTunnelDraft {
            kind: TunnelKindDraft::Remote,
            bind_port: r.bind_port,
            target_host: r.target_host.clone(),
            target_port: r.target_port,
        },
        TunnelRule::Dynamic(d) => NewTunnelDraft {
            kind: TunnelKindDraft::Dynamic,
            bind_port: d.bind_port,
            target_host: String::new(),
            target_port: 0,
        },
    }
}

fn kind_pick(
    cx: &mut Context<TunnelDockPanel>,
    kind: TunnelKindDraft,
    label: &'static str,
) -> impl IntoElement {
    div()
        .id(label)
        .cursor_pointer()
        .px_1()
        .on_click(cx.listener(move |this, _, _, cx| {
            this.kind = kind;
            cx.notify();
        }))
        .child(label)
}
