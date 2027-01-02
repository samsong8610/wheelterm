//! Empty-state welcome view in the main terminal area.

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, Context, EventEmitter, FocusHandle, Focusable, Window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelcomeAction {
    NewSshProfile,
    NewLocalShellProfile,
    ImportSshConfig,
    OpenCommandPalette,
}

pub struct WelcomePanel {
    focus: FocusHandle,
    pub pending: Option<WelcomeAction>,
}

impl WelcomePanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            pending: None,
        }
    }

    pub fn take_action(&mut self) -> Option<WelcomeAction> {
        self.pending.take()
    }
}

impl BasePanel for WelcomePanel {
    fn panel_name(&self) -> &'static str {
        "welcome"
    }

    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl Panel for WelcomePanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Terminal"
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }
}

impl EventEmitter<PanelEvent> for WelcomePanel {}
impl Focusable for WelcomePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn welcome_btn(
    cx: &mut Context<WelcomePanel>,
    id: &'static str,
    action: WelcomeAction,
    label: &'static str,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id(id)
        .cursor_pointer()
        .px_3()
        .py_2()
        .rounded(px(4.))
        .bg(theme.secondary)
        .text_color(theme.secondary_foreground)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.pending = Some(action);
            cx.notify();
        }))
        .child(label)
}

impl Render for WelcomePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id("welcome-panel")
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .bg(theme.background)
            .text_color(theme.foreground)
            .track_focus(&self.focus)
            .child(div().text_size(px(22.)).child("Welcome to WheelTerm"))
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(theme.muted_foreground)
                    .child("Create a profile or open a local shell to get started."),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(welcome_btn(
                        cx,
                        "welcome-new-ssh",
                        WelcomeAction::NewSshProfile,
                        "New SSH Profile",
                    ))
                    .child(welcome_btn(
                        cx,
                        "welcome-local-shell",
                        WelcomeAction::NewLocalShellProfile,
                        "Open Local Shell",
                    ))
                    .child(welcome_btn(
                        cx,
                        "welcome-import-ssh",
                        WelcomeAction::ImportSshConfig,
                        "Import ~/.ssh/config",
                    ))
                    .child(welcome_btn(
                        cx,
                        "welcome-cmd-palette",
                        WelcomeAction::OpenCommandPalette,
                        "Command palette (Ctrl+P, Ctrl+Shift+P)",
                    )),
            )
    }
}
