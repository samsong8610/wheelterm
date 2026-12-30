//! Pure-icon toolbar with shortcut tooltips from the keymap registry.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, MouseButton, SharedString};

use crate::vm::{KeymapAction, KeymapRegistry, TOOLBAR_BUTTON_PX, TOOLBAR_HEIGHT_PX};

#[derive(Debug, Clone, Copy)]
pub enum ToolbarAction {
    NewSsh,
    NewLocalShell,
    ImportSshConfig,
    SplitHorizontal,
    SplitVertical,
    ToggleSyncInput,
    ToggleSidebar,
    CommandPalette,
    LockScreen,
    ShowRuntimeHealth,
    OpenLogs,
    ExportDiagnostics,
}

fn tip(keymap: &KeymapRegistry, name: &str, shortcut: Option<KeymapAction>) -> SharedString {
    let label = match shortcut {
        Some(action) => {
            let chord = keymap.tooltip_label(action, cfg!(target_os = "macos"));
            if chord.is_empty() {
                name.to_string()
            } else {
                format!("{name} ({chord})")
            }
        }
        None => name.to_string(),
    };
    SharedString::from(label)
}

fn icon_button<State>(
    id: &'static str,
    glyph: &'static str,
    _tooltip: SharedString,
    active: bool,
    cx: &mut gpui_kit::Context<State>,
    on_click: impl Fn(&mut State, &mut gpui_kit::Window, &mut gpui_kit::Context<State>) + 'static,
) -> impl IntoElement
where
    State: 'static,
{
    let theme = cx.theme();
    div()
        .id(id)
        .w(px(TOOLBAR_BUTTON_PX))
        .h(px(TOOLBAR_BUTTON_PX))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .cursor_pointer()
        .bg(if active {
            theme.primary
        } else {
            theme.background
        })
        .text_color(if active {
            theme.primary_foreground
        } else {
            theme.foreground
        })
        .border_b_2()
        .border_color(if active {
            theme.primary
        } else {
            theme.background
        })
        .on_mouse_down(MouseButton::Left, {
            cx.listener(move |state, _, window, cx| on_click(state, window, cx))
        })
        .child(glyph)
}

fn sep(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .w(px(1.))
        .h(px(TOOLBAR_BUTTON_PX - 4.))
        .bg(theme.border)
        .mx_1()
}

pub struct MainToolbar;

impl MainToolbar {
    pub fn render<State>(
        keymap: &KeymapRegistry,
        sync_active: bool,
        cx: &mut gpui_kit::Context<State>,
        on_action: impl Fn(&mut State, ToolbarAction, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
            + Clone
            + 'static,
    ) -> impl IntoElement
    where
        State: 'static,
    {
        let theme = cx.theme();
        let km = keymap;
        div()
            .id("main-toolbar")
            .flex_shrink_0()
            .w_full()
            .h(px(TOOLBAR_HEIGHT_PX))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .bg(theme.background)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(icon_button(
                        "tb-new-ssh",
                        "＋",
                        tip(km, "New SSH", None),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::NewSsh, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-local-shell",
                        "⌘",
                        tip(km, "Local Shell", None),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::NewLocalShell, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-import-ssh",
                        "⤓",
                        tip(km, "Import SSH Config", Some(KeymapAction::ImportSshConfig)),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::ImportSshConfig, w, c)
                        },
                    )),
            )
            .child(sep(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(icon_button(
                        "tb-split-h",
                        "▥",
                        tip(km, "Split Right", Some(KeymapAction::SplitHorizontal)),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::SplitHorizontal, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-split-v",
                        "▤",
                        tip(km, "Split Down", Some(KeymapAction::SplitVertical)),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::SplitVertical, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-sync",
                        "⟲",
                        tip(km, "Sync Input", Some(KeymapAction::ToggleSyncInput)),
                        sync_active,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::ToggleSyncInput, w, c)
                        },
                    )),
            )
            .child(sep(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(icon_button(
                        "tb-sidebar",
                        "☰",
                        tip(km, "Toggle Sidebar", Some(KeymapAction::ToggleSidebar)),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::ToggleSidebar, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-palette",
                        "⌘P",
                        tip(km, "Command Palette", Some(KeymapAction::CommandPalette)),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::CommandPalette, w, c)
                        },
                    )),
            )
            .child(sep(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(icon_button(
                        "tb-lock",
                        "🔒",
                        tip(km, "Lock Screen", Some(KeymapAction::LockScreen)),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::LockScreen, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-health",
                        "♥",
                        tip(km, "Runtime Health", None),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::ShowRuntimeHealth, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-logs",
                        "📄",
                        tip(km, "Logs", Some(KeymapAction::OpenLogs)),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::OpenLogs, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-diag",
                        "⬡",
                        tip(km, "Diagnostics ZIP", Some(KeymapAction::OpenDiagnostics)),
                        false,
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::ExportDiagnostics, w, c)
                        },
                    )),
            )
    }
}
