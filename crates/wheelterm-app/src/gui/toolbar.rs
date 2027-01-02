//! Pure-icon toolbar with shortcut tooltips from the keymap registry.

use crate::gui::chrome_icons::TOOLBAR_ICONS;
use crate::gui::chrome_tooltips::chrome_tooltip_label;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App};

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

fn icon_button<State>(
    id: &'static str,
    icon: IconName,
    active: bool,
    tooltip: gpui_kit::SharedString,
    cx: &mut gpui_kit::Context<State>,
    on_click: impl Fn(&mut State, &mut gpui_kit::Window, &mut gpui_kit::Context<State>) + 'static,
) -> impl IntoElement
where
    State: 'static,
{
    let theme = cx.theme();
    Button::new(id)
        .icon(icon)
        .compact()
        .tooltip(tooltip)
        .accessibility_label(id)
        .when(active, |btn| {
            btn.bg(theme.primary).text_color(theme.primary_foreground)
        })
        .when(!active, |btn| btn.text_color(theme.foreground))
        .on_click(cx.listener(move |state, _, window, cx| on_click(state, window, cx)))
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
                        TOOLBAR_ICONS[0],
                        false,
                        chrome_tooltip_label(km, "New SSH", Some(KeymapAction::NewSshSession)),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::NewSsh, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-local-shell",
                        TOOLBAR_ICONS[1],
                        false,
                        chrome_tooltip_label(km, "Local Shell", Some(KeymapAction::NewLocalShell)),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::NewLocalShell, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-import-ssh",
                        TOOLBAR_ICONS[2],
                        false,
                        chrome_tooltip_label(
                            km,
                            "Import SSH Config",
                            Some(KeymapAction::ImportSshConfig),
                        ),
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
                        TOOLBAR_ICONS[3],
                        false,
                        chrome_tooltip_label(
                            km,
                            "Split Right",
                            Some(KeymapAction::SplitHorizontal),
                        ),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::SplitHorizontal, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-split-v",
                        TOOLBAR_ICONS[4],
                        false,
                        chrome_tooltip_label(km, "Split Down", Some(KeymapAction::SplitVertical)),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::SplitVertical, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-sync",
                        TOOLBAR_ICONS[5],
                        sync_active,
                        chrome_tooltip_label(km, "Sync Input", Some(KeymapAction::ToggleSyncInput)),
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
                        TOOLBAR_ICONS[6],
                        false,
                        chrome_tooltip_label(
                            km,
                            "Toggle Sidebar",
                            Some(KeymapAction::ToggleSidebar),
                        ),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::ToggleSidebar, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-palette",
                        TOOLBAR_ICONS[7],
                        false,
                        chrome_tooltip_label(
                            km,
                            "Command Palette",
                            Some(KeymapAction::CommandPalette),
                        ),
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
                        TOOLBAR_ICONS[8],
                        false,
                        chrome_tooltip_label(km, "Lock Screen", Some(KeymapAction::LockScreen)),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::LockScreen, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-health",
                        TOOLBAR_ICONS[9],
                        false,
                        chrome_tooltip_label(km, "Runtime Health", None),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::ShowRuntimeHealth, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-logs",
                        TOOLBAR_ICONS[10],
                        false,
                        chrome_tooltip_label(km, "Open Logs", Some(KeymapAction::OpenLogs)),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::OpenLogs, w, c)
                        },
                    ))
                    .child(icon_button(
                        "tb-diag",
                        TOOLBAR_ICONS[11],
                        false,
                        chrome_tooltip_label(
                            km,
                            "Export Diagnostics",
                            Some(KeymapAction::OpenDiagnostics),
                        ),
                        cx,
                        {
                            let on_action = on_action.clone();
                            move |s, w, c| on_action(s, ToolbarAction::ExportDiagnostics, w, c)
                        },
                    )),
            )
    }
}
