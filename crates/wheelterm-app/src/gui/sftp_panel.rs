//! SFTP side panel (Phase 2 M2.3 / U4 browser wiring).

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, Context, EventEmitter, FocusHandle, Focusable, Window};

use super::ui_theme::panel_surface;
use crate::vm::{SftpBrowserState, SftpPanelModel, SftpPanelPhase};

#[derive(Debug, Clone)]
pub enum SftpPanelAction {
    NavigateUp,
    Refresh,
    OpenPath(String),
    UploadRequested,
    DownloadRequested(String),
}

pub struct SftpPanel {
    focus: FocusHandle,
    pub model: SftpPanelModel,
    pub browser: SftpBrowserState,
    pub pending: Option<SftpPanelAction>,
}

impl SftpPanel {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            model: SftpPanelModel::new(),
            browser: SftpBrowserState::default(),
            pending: None,
        }
    }

    pub fn set_connected(&mut self, connected: bool, cx: &mut Context<Self>) {
        if connected {
            self.browser.set_listing("/", self.model.entries.clone());
        } else {
            self.browser.set_disconnected();
        }
        cx.notify();
    }

    pub fn take_action(&mut self) -> Option<SftpPanelAction> {
        self.pending.take()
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bg, fg) = panel_surface(cx);
        let hint = cx.theme().muted_foreground;
        if self.browser.phase == SftpPanelPhase::Disconnected {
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
                .child(
                    div()
                        .text_color(hint)
                        .child(SftpBrowserState::disconnected_hint()),
                )
                .child(
                    div()
                        .id("sftp-goto-sessions")
                        .cursor_pointer()
                        .text_color(cx.theme().link)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pending = Some(SftpPanelAction::Refresh);
                            cx.notify();
                        }))
                        .child("Refresh after connecting SSH"),
                );
        }
        div()
            .id("sftp-browser")
            .size_full()
            .p_2()
            .bg(bg)
            .text_color(fg)
            .text_size(px(12.))
            .flex()
            .flex_col()
            .gap_2()
            .track_focus(&self.focus)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("sftp-up")
                            .cursor_pointer()
                            .text_color(cx.theme().link)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pending = Some(SftpPanelAction::NavigateUp);
                                cx.notify();
                            }))
                            .child(".."),
                    )
                    .child(
                        div()
                            .id("sftp-refresh")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pending = Some(SftpPanelAction::Refresh);
                                cx.notify();
                            }))
                            .child("Refresh"),
                    )
                    .child(format!("Path: {}", self.browser.cwd)),
            )
            .children(self.browser.entries.iter().enumerate().map(|(idx, entry)| {
                let path = entry.path.clone();
                let name = entry.name.clone();
                let is_dir = entry.is_dir;
                div()
                    .id(format!("sftp-entry-{idx}"))
                    .cursor_pointer()
                    .py(px(1.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if is_dir {
                            this.pending = Some(SftpPanelAction::OpenPath(path.clone()));
                        } else {
                            this.pending = Some(SftpPanelAction::DownloadRequested(path.clone()));
                        }
                        cx.notify();
                    }))
                    .child(if is_dir {
                        format!("{name}/")
                    } else {
                        format!("{name}  ({})", entry.permissions_display)
                    })
            }))
            .child(
                div()
                    .id("sftp-upload")
                    .cursor_pointer()
                    .mt_2()
                    .text_color(cx.theme().link)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pending = Some(SftpPanelAction::UploadRequested);
                        cx.notify();
                    }))
                    .child("Upload file…"),
            )
            .when(!self.browser.status.is_empty(), |el| {
                el.child(div().text_color(hint).child(self.browser.status.clone()))
            })
            .when(!self.model.tasks.is_empty(), |el| {
                el.children(self.model.tasks.iter().map(|t| {
                    let pct = t
                        .progress
                        .total_bytes
                        .map(|total| {
                            if total == 0 {
                                0
                            } else {
                                ((t.progress.transferred_bytes * 100) / total) as u32
                            }
                        })
                        .unwrap_or(0);
                    let state = format!("{:?}", t.state);
                    format!(
                        "{} {:?} {} — {state} ({pct}%)",
                        t.direction,
                        t.remote_path,
                        t.local_path.display()
                    )
                }))
            })
    }
}
