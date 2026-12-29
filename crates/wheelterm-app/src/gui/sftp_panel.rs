//! SFTP side panel (Phase 2 M2.3).

use gpui_kit::prelude::*;
use gpui_kit::{div, rgb, App, Context, Window};

use crate::vm::SftpPanelModel;

pub struct SftpPanel {
    pub model: SftpPanelModel,
    message: String,
}

impl SftpPanel {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            model: SftpPanelModel::new(),
            message: String::new(),
        }
    }

    pub fn set_message(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.message = msg.into();
        cx.notify();
    }
}

impl Render for SftpPanel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().text_color(rgb(0xd4d4d4)).child(format!(
            "SFTP: {} · {} entries · {} tasks · {}",
            self.model.cwd,
            self.model.entries.len(),
            self.model.tasks.len(),
            self.message
        ))
    }
}
