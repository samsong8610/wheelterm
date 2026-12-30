//! Composes the main workspace dock: fixed-width left rail + flexible terminal area.

use gpui_kit::component::dock::{panel_handle, DockLayout};
use gpui_kit::{px, App, Entity, Pixels};

use super::session_sidebar::SessionSidebar;
use super::tunnel_dock::TunnelDockPanel;
use crate::vm::SIDE_RAIL_WIDTH_PX;

pub const SIDE_RAIL_WIDTH: Pixels = px(SIDE_RAIL_WIDTH_PX);

pub fn workspace_shell(
    sidebar: &Entity<SessionSidebar>,
    tunnel: &Entity<TunnelDockPanel>,
    main_column: DockLayout,
    cx: &App,
) -> DockLayout {
    let left = DockLayout::tabs()
        .panel_view(panel_handle(sidebar.clone()), cx)
        .panel_view(panel_handle(tunnel.clone()), cx);
    DockLayout::h_split()
        .child(left, Some(SIDE_RAIL_WIDTH))
        .child(main_column, None)
}
