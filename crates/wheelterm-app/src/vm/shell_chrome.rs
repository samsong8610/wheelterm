//! Activity rail, sidebar width, pane constraints, and UI zoom (headless).

use serde::{Deserialize, Serialize};

use super::dock_state::{DockNode, SplitAxis};

pub const MENU_BAR_HEIGHT_PX: f32 = 28.0;
pub const TOOLBAR_HEIGHT_PX: f32 = 36.0;
pub const TOOLBAR_BUTTON_PX: f32 = 28.0;
pub const ACTIVITY_RAIL_WIDTH_PX: f32 = 44.0;
pub const SIDEBAR_DEFAULT_WIDTH_PX: f32 = 260.0;
pub const SIDEBAR_MIN_WIDTH_PX: f32 = 220.0;
pub const SIDEBAR_MAX_WIDTH_PX: f32 = 420.0;
pub const PANE_MIN_WIDTH_PX: f32 = 200.0;
pub const PANE_MIN_HEIGHT_PX: f32 = 120.0;
pub const SPLIT_HANDLE_HIT_PX: f32 = 5.0;
pub const DEFAULT_SPLIT_RATIO: f32 = 0.5;

pub const ZOOM_MIN: f32 = 0.75;
pub const ZOOM_MAX: f32 = 1.5;
pub const ZOOM_STEP: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityRailView {
    Sessions,
    Tunnels,
    Sftp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChromeLayoutState {
    pub sidebar_width_px: f32,
    pub sidebar_visible: bool,
    pub active_view: ActivityRailView,
}

impl Default for ChromeLayoutState {
    fn default() -> Self {
        Self {
            sidebar_width_px: SIDEBAR_DEFAULT_WIDTH_PX,
            sidebar_visible: true,
            active_view: ActivityRailView::Sessions,
        }
    }
}

impl ChromeLayoutState {
    pub fn clamp_sidebar_width(width: f32) -> f32 {
        width.clamp(SIDEBAR_MIN_WIDTH_PX, SIDEBAR_MAX_WIDTH_PX)
    }

    pub fn set_sidebar_width(&mut self, width: f32) {
        self.sidebar_width_px = Self::clamp_sidebar_width(width);
    }

    pub fn select_rail_view(&mut self, view: ActivityRailView) {
        if self.active_view == view && self.sidebar_visible {
            self.sidebar_visible = false;
        } else {
            self.active_view = view;
            self.sidebar_visible = true;
        }
    }

    pub fn total_left_chrome_width(&self) -> f32 {
        if !self.sidebar_visible {
            return ACTIVITY_RAIL_WIDTH_PX;
        }
        ACTIVITY_RAIL_WIDTH_PX + self.sidebar_width_px
    }

    /// Sidebar width drag handle and separator are shown only when the sidebar is expanded.
    pub fn sidebar_resize_handle_visible(&self) -> bool {
        self.sidebar_visible
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct UiZoomState {
    pub scale: f32,
}

impl UiZoomState {
    pub fn new() -> Self {
        Self { scale: 1.0 }
    }

    pub fn zoom_in(&mut self) {
        self.scale = (self.scale + ZOOM_STEP).min(ZOOM_MAX);
    }

    pub fn zoom_out(&mut self) {
        self.scale = (self.scale - ZOOM_STEP).max(ZOOM_MIN);
    }

    pub fn reset(&mut self) {
        self.scale = 1.0;
    }
}

pub fn reset_split_ratio(node: &mut DockNode) {
    reset_split_ratio_inner(node);
}

fn reset_split_ratio_inner(node: &mut DockNode) {
    match node {
        DockNode::Split {
            ratio,
            first,
            second,
            ..
        } => {
            *ratio = DEFAULT_SPLIT_RATIO;
            reset_split_ratio_inner(first);
            reset_split_ratio_inner(second);
        }
        DockNode::Tabs { .. } => {}
    }
}

pub fn split_ratio_for_axis(node: &DockNode, axis: SplitAxis) -> Option<f32> {
    match node {
        DockNode::Split { axis: a, ratio, .. } if *a == axis => Some(*ratio),
        DockNode::Split { first, second, .. } => {
            split_ratio_for_axis(first, axis).or_else(|| split_ratio_for_axis(second, axis))
        }
        DockNode::Tabs { .. } => None,
    }
}

pub fn pane_size_ok(width: f32, height: f32) -> bool {
    width >= PANE_MIN_WIDTH_PX && height >= PANE_MIN_HEIGHT_PX
}

/// Clamp initial window size to available work area (logical pixels).
pub fn clamp_window_size(
    requested_w: f32,
    requested_h: f32,
    work_w: f32,
    work_h: f32,
) -> (f32, f32) {
    let max_w = work_w.max(320.0);
    let max_h = work_h.max(240.0);
    (requested_w.min(max_w), requested_h.min(max_h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::DockNode;

    #[test]
    fn activity_rail_toggles_sidebar_on_same_view() {
        let mut chrome = ChromeLayoutState::default();
        assert!(chrome.sidebar_visible);
        chrome.select_rail_view(ActivityRailView::Sessions);
        assert!(!chrome.sidebar_visible);
        chrome.select_rail_view(ActivityRailView::Tunnels);
        assert_eq!(chrome.active_view, ActivityRailView::Tunnels);
        assert!(chrome.sidebar_visible);
        chrome.select_rail_view(ActivityRailView::Tunnels);
        assert!(!chrome.sidebar_visible);
    }

    #[test]
    fn sidebar_width_clamped_to_design_range() {
        assert_eq!(
            ChromeLayoutState::clamp_sidebar_width(100.0),
            SIDEBAR_MIN_WIDTH_PX
        );
        assert_eq!(
            ChromeLayoutState::clamp_sidebar_width(900.0),
            SIDEBAR_MAX_WIDTH_PX
        );
        assert_eq!(
            ChromeLayoutState::clamp_sidebar_width(260.0),
            SIDEBAR_DEFAULT_WIDTH_PX
        );
    }

    #[test]
    fn zoom_step_and_clamp() {
        let mut z = UiZoomState::new();
        for _ in 0..10 {
            z.zoom_in();
        }
        assert_eq!(z.scale, ZOOM_MAX);
        for _ in 0..20 {
            z.zoom_out();
        }
        assert_eq!(z.scale, ZOOM_MIN);
        z.reset();
        assert_eq!(z.scale, 1.0);
    }

    #[test]
    fn double_click_resets_split_ratio() {
        let mut node = DockNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.33,
            first: Box::new(DockNode::default()),
            second: Box::new(DockNode::Split {
                axis: SplitAxis::Vertical,
                ratio: 0.8,
                first: Box::new(DockNode::default()),
                second: Box::new(DockNode::default()),
            }),
        };
        reset_split_ratio(&mut node);
        assert_eq!(
            split_ratio_for_axis(&node, SplitAxis::Horizontal),
            Some(0.5)
        );
        assert_eq!(split_ratio_for_axis(&node, SplitAxis::Vertical), Some(0.5));
    }

    #[test]
    fn pane_minimum_size_rule() {
        assert!(pane_size_ok(200.0, 120.0));
        assert!(!pane_size_ok(199.0, 120.0));
        assert!(!pane_size_ok(200.0, 119.0));
    }

    #[test]
    fn sidebar_resize_hidden_when_sidebar_collapsed() {
        let mut chrome = ChromeLayoutState::default();
        assert!(chrome.sidebar_resize_handle_visible());
        chrome.sidebar_visible = false;
        assert!(!chrome.sidebar_resize_handle_visible());
    }
}
