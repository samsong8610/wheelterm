//! Phase 0 GPUI Kit spike — dual-split Dock, quick connect, terminal grid view.

mod bridge;
mod terminal_view;

use std::sync::Arc;

use gpui_kit::component::dock::{
    panel_handle, BasePanel, DockArea, DockLayout, DockSkin, Panel, PanelControl, PanelEvent,
};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Window,
    WindowOptions,
};
use parking_lot::Mutex;
use wheelterm_core::{Profile, SshTransportConfig, TransportConfig};

use crate::gui::bridge::SessionBridge;
use crate::gui::terminal_view::TerminalPanel;

pub fn run() {
    gpui_kit::application().run(|cx: &mut App| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| RootView::new(window, cx))
        })
        .detach();
    });
}

struct RootView {
    dock: Entity<DockArea>,
    #[allow(dead_code)]
    bridge: Arc<SessionBridge>,
}

impl RootView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let bridge = Arc::new(SessionBridge::new());
        let (area, skin) = DockSkin::dock_area("wheelterm-main", None, window, cx);
        skin.set_panel_style(gpui_kit::component::dock::PanelStyle::TabBar, cx);

        let left = cx.new(|cx| TerminalPanel::new("shell-a", bridge.clone(), window, cx));
        let right = cx.new(|cx| TerminalPanel::new("shell-b", bridge.clone(), window, cx));
        let connect = cx.new(|cx| QuickConnect::new(bridge.clone(), window, cx));

        let layout = DockLayout::h_split()
            .child(
                DockLayout::tabs()
                    .panel_view(panel_handle(left), cx)
                    .panel_view(panel_handle(connect), cx),
                None,
            )
            .child(DockLayout::tabs().panel_view(panel_handle(right), cx), None);
        area.update(cx, |dock, cx| dock.set_center(layout, window, cx));

        cx.spawn({
            let bridge = bridge.clone();
            async move |_this, cx| {
                bridge.run_event_loop(cx).await;
            }
        })
        .detach();

        Self { dock: area, bridge }
    }
}

impl Render for RootView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.dock.clone())
    }
}

struct QuickConnect {
    focus: FocusHandle,
    host: Entity<InputState>,
    user: Entity<InputState>,
    bridge: Arc<SessionBridge>,
    status: Arc<Mutex<String>>,
}

impl QuickConnect {
    fn new(bridge: Arc<SessionBridge>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            host: cx.new(|cx| InputState::new(window, cx)),
            user: cx.new(|cx| InputState::new(window, cx)),
            bridge,
            status: Arc::new(Mutex::new(String::from("Disconnected"))),
        }
    }

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let host_line = self.host.read(cx).value().to_string();
        let user = self.user.read(cx).value().to_string();
        let (host, port) = if let Some((h, p)) = host_line.split_once(':') {
            (h.to_string(), p.parse().unwrap_or(22))
        } else {
            (host_line, 22)
        };
        let profile = Profile::new(
            "quick",
            TransportConfig::Ssh(SshTransportConfig {
                host: host.clone(),
                port,
                username: user,
                password: std::env::var("WHEELTERM_SSH_PASSWORD").ok(),
                private_key_path: std::env::var("WHEELTERM_SSH_KEY").ok(),
                ..Default::default()
            }),
        );
        *self.status.lock() = format!("Connecting to {host}:{port}...");
        self.bridge.connect(profile);
        cx.notify();
        let _ = window;
    }
}

impl BasePanel for QuickConnect {
    fn panel_name(&self) -> &'static str {
        "connect"
    }
}

impl Panel for QuickConnect {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Quick Connect"
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }
}

impl EventEmitter<PanelEvent> for QuickConnect {}
impl Focusable for QuickConnect {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for QuickConnect {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.status.lock().clone();
        div()
            .id("quick-connect")
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .track_focus(&self.focus)
            .child("Host:port")
            .child(Input::new(&self.host))
            .child("User")
            .child(Input::new(&self.user))
            .child(status)
            .child(
                div()
                    .id("connect-btn")
                    .px_3()
                    .py_1()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.connect(window, cx);
                    }))
                    .child("Connect (dual shell)"),
            )
    }
}
