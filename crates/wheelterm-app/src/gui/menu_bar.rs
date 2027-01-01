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
    ThemeWheelTermDark,
    ThemeWheelTermLight,
    ImportCustomTheme,
    OpenThemesFolder,
    KeymapWheelTermDefault,
    KeymapVsCode,
    KeymapZed,
    KeymapVisualStudio,
    KeymapEclipse,
    ExportKeymapJson,
    ImportKeymapJson,
    /// Index into the app's custom theme quick-pick list (built when opening View).
    SwitchCustomTheme(usize),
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
            MenuItemSpec {
                label: "Theme: WheelTerm Dark",
                action: MenuAction::ThemeWheelTermDark,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Theme: WheelTerm Light",
                action: MenuAction::ThemeWheelTermLight,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Import Custom Theme…",
                action: MenuAction::ImportCustomTheme,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Open Themes Folder",
                action: MenuAction::OpenThemesFolder,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Keymap: WheelTerm Default",
                action: MenuAction::KeymapWheelTermDefault,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Keymap: VS Code",
                action: MenuAction::KeymapVsCode,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Keymap: Zed",
                action: MenuAction::KeymapZed,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Keymap: Visual Studio",
                action: MenuAction::KeymapVisualStudio,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Keymap: Eclipse",
                action: MenuAction::KeymapEclipse,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Export Keymap JSON…",
                action: MenuAction::ExportKeymapJson,
                shortcut: None,
            },
            MenuItemSpec {
                label: "Import Keymap JSON…",
                action: MenuAction::ImportKeymapJson,
                shortcut: None,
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
        extra_theme_labels: &[String],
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
        let static_items = menu.items.iter().map(|item| {
            let shortcut = item
                .shortcut
                .map(|a| shortcut_label(keymap, a))
                .unwrap_or_default();
            let action = item.action;
            (item.label.to_string(), action, shortcut)
        });
        let custom_items = extra_theme_labels.iter().enumerate().map(|(idx, label)| {
            (
                label.clone(),
                MenuAction::SwitchCustomTheme(idx),
                String::new(),
            )
        });
        let rows: Vec<(String, MenuAction, String)> = static_items.chain(custom_items).collect();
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
