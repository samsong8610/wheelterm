//! In-window menu bar (Windows / Linux). macOS uses native `App::set_menus`.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, MouseButton};

use crate::vm::{KeymapAction, KeymapRegistry, MENU_BAR_HEIGHT_PX};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    CommandPalette,
    NewSshProfile,
    NewLocalShell,
    NewSerialProfile,
    ImportSshConfig,
    Copy,
    Paste,
    FindInTerminal,
    OpenSettings,
    SplitHorizontal,
    SplitVertical,
    ToggleSidebar,
    ToggleSyncInput,
    CloseTab,
    LockScreen,
    OpenLogs,
    ExportDiagnostics,
    ShowRuntimeHealth,
    StartSessionLog,
    StopSessionLog,
    OpenTunnels,
    OpenSftp,
    ZoomIn,
    ZoomOut,
    ZoomReset,
}

#[derive(Debug, Clone)]
struct MenuItemSpec {
    label: &'static str,
    action: MenuAction,
    shortcut: Option<KeymapAction>,
}

#[derive(Debug, Clone)]
struct TopMenuSpec {
    title: &'static str,
    items: &'static [MenuItemSpec],
}

const TOP_MENUS: &[TopMenuSpec] = &[
    TopMenuSpec {
        title: "File",
        items: &[
            MenuItemSpec {
                label: "New SSH Profile…",
                action: MenuAction::NewSshProfile,
                shortcut: Some(KeymapAction::NewSshSession),
            },
            MenuItemSpec {
                label: "New Serial Profile…",
                action: MenuAction::NewSerialProfile,
                shortcut: None,
            },
            MenuItemSpec {
                label: "New Local Shell",
                action: MenuAction::NewLocalShell,
                shortcut: Some(KeymapAction::NewLocalShell),
            },
            MenuItemSpec {
                label: "Import SSH Config…",
                action: MenuAction::ImportSshConfig,
                shortcut: Some(KeymapAction::ImportSshConfig),
            },
        ],
    },
    TopMenuSpec {
        title: "Edit",
        items: &[
            MenuItemSpec {
                label: "Copy",
                action: MenuAction::Copy,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Paste",
                action: MenuAction::Paste,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Find in Terminal…",
                action: MenuAction::FindInTerminal,
                shortcut: Some(KeymapAction::FindInTerminal),
            },
            MenuItemSpec {
                label: "Settings…",
                action: MenuAction::OpenSettings,
                shortcut: Some(KeymapAction::OpenSettings),
            },
        ],
    },
    TopMenuSpec {
        title: "Session",
        items: &[
            MenuItemSpec {
                label: "Command Palette…",
                action: MenuAction::CommandPalette,
                shortcut: Some(KeymapAction::CommandPalette),
            },
            MenuItemSpec {
                label: "Close Tab",
                action: MenuAction::CloseTab,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Toggle Sync Input",
                action: MenuAction::ToggleSyncInput,
                shortcut: Some(KeymapAction::ToggleSyncInput),
            },
            MenuItemSpec {
                label: "Start Session Log",
                action: MenuAction::StartSessionLog,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Stop Session Log",
                action: MenuAction::StopSessionLog,
                shortcut: None,
            },
        ],
    },
    TopMenuSpec {
        title: "View",
        items: &[
            MenuItemSpec {
                label: "Split Right",
                action: MenuAction::SplitHorizontal,
                shortcut: Some(KeymapAction::SplitHorizontal),
            },
            MenuItemSpec {
                label: "Split Down",
                action: MenuAction::SplitVertical,
                shortcut: Some(KeymapAction::SplitVertical),
            },
            MenuItemSpec {
                label: "Toggle Sidebar",
                action: MenuAction::ToggleSidebar,
                shortcut: Some(KeymapAction::ToggleSidebar),
            },
            MenuItemSpec {
                label: "Tunnels Panel",
                action: MenuAction::OpenTunnels,
                shortcut: None,
            },
            MenuItemSpec {
                label: "SFTP Panel",
                action: MenuAction::OpenSftp,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Zoom In",
                action: MenuAction::ZoomIn,
                shortcut: Some(KeymapAction::ZoomIn),
            },
            MenuItemSpec {
                label: "Zoom Out",
                action: MenuAction::ZoomOut,
                shortcut: Some(KeymapAction::ZoomOut),
            },
            MenuItemSpec {
                label: "Reset Zoom",
                action: MenuAction::ZoomReset,
                shortcut: Some(KeymapAction::ZoomReset),
            },
        ],
    },
    TopMenuSpec {
        title: "Tools",
        items: &[
            MenuItemSpec {
                label: "Open Logs Folder",
                action: MenuAction::OpenLogs,
                shortcut: Some(KeymapAction::OpenLogs),
            },
            MenuItemSpec {
                label: "Export Diagnostics ZIP",
                action: MenuAction::ExportDiagnostics,
                shortcut: Some(KeymapAction::OpenDiagnostics),
            },
            MenuItemSpec {
                label: "Runtime Health",
                action: MenuAction::ShowRuntimeHealth,
                shortcut: None,
            },
        ],
    },
    TopMenuSpec {
        title: "Help",
        items: &[MenuItemSpec {
            label: "Lock Screen",
            action: MenuAction::LockScreen,
            shortcut: Some(KeymapAction::LockScreen),
        }],
    },
];

fn shortcut_label(keymap: &KeymapRegistry, action: KeymapAction) -> String {
    keymap.tooltip_label(action, cfg!(target_os = "macos"))
}

pub struct InWindowMenuBar;

impl InWindowMenuBar {
    pub fn render<State>(
        open_top: Option<usize>,
        keymap: &KeymapRegistry,
        cx: &mut gpui_kit::Context<State>,
        on_toggle_top: impl Fn(&mut State, usize, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
            + Clone
            + 'static,
    ) -> impl IntoElement
    where
        State: 'static,
    {
        let theme = cx.theme();
        let mut bar = div()
            .id("in-window-menu-bar")
            .flex_shrink_0()
            .w_full()
            .h(px(MENU_BAR_HEIGHT_PX))
            .flex()
            .items_stretch()
            .bg(theme.background)
            .border_b_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .text_color(theme.foreground);

        for (idx, menu) in TOP_MENUS.iter().enumerate() {
            let is_open = open_top == Some(idx);
            bar = bar.child(
                div()
                    .id(("menu-top", idx))
                    .px_2()
                    .h(px(MENU_BAR_HEIGHT_PX))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .bg(if is_open {
                        theme.popover
                    } else {
                        theme.background
                    })
                    .on_mouse_down(MouseButton::Left, {
                        let on_toggle_top = on_toggle_top.clone();
                        cx.listener(move |state, _, window, cx| {
                            on_toggle_top(state, idx, window, cx)
                        })
                    })
                    .child(menu.title),
            );
        }
        bar
    }

    pub fn render_dropdown<State>(
        open_top: usize,
        keymap: &KeymapRegistry,
        cx: &mut gpui_kit::Context<State>,
        on_action: impl Fn(&mut State, MenuAction, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
            + Clone
            + 'static,
    ) -> impl IntoElement
    where
        State: 'static,
    {
        let theme = cx.theme();
        let menu = &TOP_MENUS[open_top];
        let left = (open_top as f32) * 48.0;
        let rows: Vec<(String, MenuAction, String)> = menu
            .items
            .iter()
            .map(|item| {
                let shortcut = item
                    .shortcut
                    .map(|a| shortcut_label(keymap, a))
                    .unwrap_or_default();
                (item.label.to_string(), item.action, shortcut)
            })
            .collect();
        div()
            .absolute()
            .left(px(left))
            .top(px(MENU_BAR_HEIGHT_PX))
            .min_w(px(220.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .text_color(theme.foreground)
            .shadow_sm()
            .py_1()
            .children(rows.into_iter().map(|(label, action, shortcut)| {
                div()
                    .flex()
                    .justify_between()
                    .gap_4()
                    .px_3()
                    .py_1()
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.secondary))
                    .on_mouse_down(MouseButton::Left, {
                        let on_action = on_action.clone();
                        cx.listener(move |state, _, window, cx| {
                            on_action(state, action, window, cx)
                        })
                    })
                    .child(label)
                    .child(div().text_color(theme.muted_foreground).child(shortcut))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_menu_excludes_theme_and_keymap_entries() {
        let view = TOP_MENUS
            .iter()
            .find(|m| m.title == "View")
            .expect("View menu");
        for item in view.items {
            assert!(
                !item.label.starts_with("Theme:"),
                "theme items belong in Settings / command palette: {}",
                item.label
            );
            assert!(
                !item.label.starts_with("Keymap:"),
                "keymap items belong in Settings: {}",
                item.label
            );
        }
    }
}
