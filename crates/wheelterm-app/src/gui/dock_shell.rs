//! Resizable sidebar column + flexible terminal workspace.

use gpui_kit::component::dock::{panel_handle, DockLayout};
use gpui_kit::{px, App, Entity, Pixels};
use std::collections::HashMap;

use super::session_sidebar::SessionSidebar;
use super::sftp_panel::SftpPanel;
use super::terminal_view::TerminalPanel;
use super::tunnel_dock::TunnelDockPanel;
use super::welcome_panel::WelcomePanel;
use crate::vm::{
    dock_panel_active_index, ActivityRailView, ChromeLayoutState, DockNode, DockSessionRegistry,
    SplitAxis,
};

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

pub fn main_column_from_layout(
    registry: &DockSessionRegistry,
    terminals: &HashMap<usize, Entity<TerminalPanel>>,
    welcome: &Entity<WelcomePanel>,
    workspace_span_px: f32,
    cx: &App,
) -> DockLayout {
    layout_from_node(
        &registry.layout,
        registry,
        terminals,
        welcome,
        workspace_span_px,
        cx,
    )
}

fn layout_from_node(
    node: &DockNode,
    registry: &DockSessionRegistry,
    terminals: &HashMap<usize, Entity<TerminalPanel>>,
    welcome: &Entity<WelcomePanel>,
    span_px: f32,
    cx: &App,
) -> DockLayout {
    let welcome_view = panel_handle(welcome.clone());
    match node {
        DockNode::Tabs { tab_ids, active } => {
            let panel_active = dock_panel_active_index(*active, tab_ids.len());
            let mut tabs = DockLayout::tabs().active_index(panel_active);
            tabs = tabs.panel_view(welcome_view.clone(), cx);
            for tab_id in tab_ids {
                if let Some(tab) = registry.tabs.get(tab_id) {
                    if let Some(term) = terminals.get(&tab.slot) {
                        tabs = tabs.panel_view(panel_handle(term.clone()), cx);
                    }
                }
            }
            tabs
        }
        DockNode::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let first_layout = layout_from_node(first, registry, terminals, welcome, span_px, cx);
            let second_layout = layout_from_node(second, registry, terminals, welcome, span_px, cx);
            let first_size = match axis {
                SplitAxis::Horizontal => Some(px((span_px * ratio).max(200.0))),
                SplitAxis::Vertical => Some(px((span_px * ratio).max(120.0))),
            };
            match axis {
                SplitAxis::Horizontal => DockLayout::h_split()
                    .child(first_layout, first_size)
                    .child(second_layout, None),
                SplitAxis::Vertical => DockLayout::v_split()
                    .child(first_layout, first_size)
                    .child(second_layout, None),
            }
        }
    }
}

fn sidebar_width_px(chrome: &ChromeLayoutState) -> Option<Pixels> {
    if chrome.sidebar_visible {
        Some(px(chrome.sidebar_width_px))
    } else {
        Some(px(0.))
    }
}
