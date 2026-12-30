//! SFTP side panel (Phase 2 M2.3).

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, Context, EventEmitter, FocusHandle, Focusable, Window};

use super::ui_theme::panel_surface;
use crate::vm::SftpPanelModel;

pub struct SftpPanel {
    focus: FocusHandle,
    pub model: SftpPanelModel,
    pub connected: bool,
    message: String,
}

impl SftpPanel {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            model: SftpPanelModel::new(),
            connected: false,
            message: String::new(),
        }
    }

    pub fn set_connected(&mut self, connected: bool, cx: &mut Context<Self>) {
        self.connected = connected;
        cx.notify();
    }

    pub fn set_message(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.message = msg.into();
        cx.notify();
    }
}

impl BasePanel for SftpPanel {
    fn panel_name(&self) -> &'static str {
        "sftp"
    }
}

impl Panel for SftpPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "SFTP"
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }
}

impl EventEmitter<PanelEvent> for SftpPanel {}
impl Focusable for SftpPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SftpPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bg, fg) = panel_surface(cx);
        if !self.connected {
            return div()
                .id("sftp-empty")
                .size_full()
                .p_3()
                .bg(bg)
                .text_color(fg)
                .flex()
                .flex_col()
                .gap_2()
                .child("SFTP")
                .child("Connect a session with SFTP support, then open a profile from the sidebar.")
                .child("Transfers and remote file browsing will appear here.");
        }
        div()
            .id("sftp-browser")
            .size_full()
            .p_2()
            .bg(bg)
            .text_color(fg)
            .text_size(px(12.))
            .child(format!(
                "{} — {} entries, {} tasks. {}",
                self.model.cwd,
                self.model.entries.len(),
                self.model.tasks.len(),
                self.message
            ))
    }
}
