//! Import `~/.ssh/config` workflow UI.

use gpui_kit::prelude::*;
use gpui_kit::{div, rgb, App, Context, Window};

use crate::vm::SshConfigImportModel;

pub struct SshImportModal {
    pub model: Option<SshConfigImportModel>,
    status: String,
}

impl SshImportModal {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            model: None,
            status: String::new(),
        }
    }

    pub fn load(&mut self, model: SshConfigImportModel, cx: &mut Context<Self>) {
        self.model = Some(model);
        self.status.clear();
        cx.notify();
    }
}

impl Render for SshImportModal {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let summary = self
            .model
            .as_ref()
            .map(|m| {
                format!(
                    "{} hosts · {} risk warnings",
                    m.entries.len(),
                    m.risk_count()
                )
            })
            .unwrap_or_else(|| "No config loaded".into());
        div()
            .text_color(rgb(0xd4d4d4))
            .child(format!("SSH config import — {summary}. {}", self.status))
    }
}
