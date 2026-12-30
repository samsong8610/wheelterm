//! Resizable sidebar column + flexible terminal workspace.

use gpui_kit::component::dock::{panel_handle, DockLayout};
use gpui_kit::{px, App, Entity, Pixels};

use super::session_sidebar::SessionSidebar;
use super::sftp_panel::SftpPanel;
use super::tunnel_dock::TunnelDockPanel;
use crate::vm::{ActivityRailView, ChromeLayoutState};

pub fn workspace_shell(
    chrome: &ChromeLayoutState,
    sidebar: &Entity<SessionSidebar>,
    tunnel: &Entity<TunnelDockPanel>,
    sftp: &Entity<SftpPanel>,
    main_column: DockLayout,
    cx: &App,
) -> DockLayout {
    let active = match chrome.active_view {
        ActivityRailView::Sessions => panel_handle(sidebar.clone()),
        ActivityRailView::Tunnels => panel_handle(tunnel.clone()),
        ActivityRailView::Sftp => panel_handle(sftp.clone()),
    };
    let left = DockLayout::tabs().panel_view(active, cx);
    DockLayout::h_split()
        .child(left, sidebar_width_px(chrome))
        .child(main_column, None)
}

fn sidebar_width_px(chrome: &ChromeLayoutState) -> Option<Pixels> {
    if chrome.sidebar_visible {
        Some(px(chrome.sidebar_width_px))
    } else {
        Some(px(0.))
    }
}
