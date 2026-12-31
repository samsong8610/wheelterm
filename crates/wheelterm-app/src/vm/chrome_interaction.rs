//! Sidebar width drag, split ratio drag, and session tree filter (headless).

use std::collections::HashSet;

use uuid::Uuid;

use super::dock_state::{DockNode, SplitAxis};
use super::session_tree::{SessionTreeModel, SessionTreeNode};
use super::shell_chrome::{
    ChromeLayoutState, DEFAULT_SPLIT_RATIO, PANE_MIN_HEIGHT_PX, PANE_MIN_WIDTH_PX,
    SIDEBAR_MAX_WIDTH_PX, SIDEBAR_MIN_WIDTH_PX,
};
use wheelterm_core::ProfileId;

#[derive(Debug, Default, Clone)]
pub struct SessionSidebarFilter {
    pub query: String,
    pub collapsed_groups: HashSet<Uuid>,
}

impl SessionSidebarFilter {
    pub fn set_query(&mut self, query: String) {
        self.query = query;
    }

    pub fn toggle_group(&mut self, group_id: Uuid) {
        if self.collapsed_groups.contains(&group_id) {
            self.collapsed_groups.remove(&group_id);
        } else {
            self.collapsed_groups.insert(group_id);
        }
    }

    pub fn expand_group(&mut self, group_id: Uuid) {
        self.collapsed_groups.remove(&group_id);
    }

    pub fn collapse_group(&mut self, group_id: Uuid) {
        self.collapsed_groups.insert(group_id);
    }

    pub fn expand_all(&mut self) {
        self.collapsed_groups.clear();
    }

    pub fn collapse_all_groups(&mut self, tree: &SessionTreeModel) {
        self.collapsed_groups = all_group_ids(tree);
    }

    pub fn is_collapsed(&self, group_id: Uuid) -> bool {
        self.collapsed_groups.contains(&group_id)
    }

    /// Filter by name, host label, or group name (case-insensitive).
    pub fn filter_tree(&self, tree: &SessionTreeModel) -> SessionTreeModel {
        let q = self.query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return tree.clone();
        }
        SessionTreeModel {
            roots: filter_nodes(&tree.roots, &q, &self.collapsed_groups),
        }
    }
}

fn all_group_ids(tree: &SessionTreeModel) -> HashSet<Uuid> {
    let mut out = HashSet::new();
    walk_groups(&tree.roots, &mut out);
    out
}

fn walk_groups(nodes: &[SessionTreeNode], out: &mut HashSet<Uuid>) {
    for node in nodes {
        if let SessionTreeNode::Group { id, children, .. } = node {
            out.insert(*id);
            walk_groups(children, out);
        }
    }
}

fn filter_nodes(
    nodes: &[SessionTreeNode],
    q: &str,
    collapsed: &HashSet<Uuid>,
) -> Vec<SessionTreeNode> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            SessionTreeNode::Group { id, name, children } => {
                let filtered_children = filter_nodes(children, q, collapsed);
                let group_matches = name.to_ascii_lowercase().contains(q);
                if group_matches || !filtered_children.is_empty() {
                    let kids = if collapsed.contains(id) {
                        Vec::new()
                    } else {
                        filtered_children
                    };
                    out.push(SessionTreeNode::Group {
                        id: *id,
                        name: name.clone(),
                        children: kids,
                    });
                }
            }
            SessionTreeNode::Profile {
                id,
                name,
                host_label,
            } => {
                if name.to_ascii_lowercase().contains(q)
                    || host_label.to_ascii_lowercase().contains(q)
                {
                    out.push(SessionTreeNode::Profile {
                        id: *id,
                        name: name.clone(),
                        host_label: host_label.clone(),
                    });
                }
            }
        }
    }
    out
}

impl SessionTreeModel {
    pub fn clone_filtered(&self, filter: &SessionSidebarFilter) -> SessionTreeModel {
        filter.filter_tree(self)
    }
}

pub fn sidebar_width_after_drag(start_width: f32, delta_px: f32) -> f32 {
    ChromeLayoutState::clamp_sidebar_width(start_width + delta_px)
}

pub fn split_ratio_after_drag(
    axis: SplitAxis,
    total_px: f32,
    current_ratio: f32,
    delta_px: f32,
) -> f32 {
    if total_px <= 0.0 {
        return current_ratio.clamp(0.05, 0.95);
    }
    let first_px = total_px * current_ratio + delta_px;
    let min_first = match axis {
        SplitAxis::Horizontal => PANE_MIN_WIDTH_PX,
        SplitAxis::Vertical => PANE_MIN_HEIGHT_PX,
    };
    let max_first = total_px - min_first;
    let clamped_first = first_px.clamp(min_first, max_first.max(min_first));
    (clamped_first / total_px).clamp(0.05, 0.95)
}

pub fn apply_split_ratio(node: &mut DockNode, path: &[usize], ratio: f32) {
    apply_split_ratio_at(node, path, 0, ratio);
}

fn apply_split_ratio_at(node: &mut DockNode, path: &[usize], depth: usize, ratio: f32) {
    match node {
        DockNode::Split {
            ratio: r,
            first,
            second,
            ..
        } => {
            if depth == path.len() {
                *r = ratio;
                return;
            }
            let branch = path[depth];
            if branch == 0 {
                apply_split_ratio_at(first, path, depth + 1, ratio);
            } else {
                apply_split_ratio_at(second, path, depth + 1, ratio);
            }
        }
        DockNode::Tabs { .. } => {}
    }
}

pub fn reset_split_at_path(node: &mut DockNode, path: &[usize]) {
    apply_split_ratio(node, path, DEFAULT_SPLIT_RATIO);
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplitHandleLayout {
    pub path: Vec<usize>,
    pub axis: SplitAxis,
    pub ratio: f32,
    /// Center of the hit zone in workspace coordinates (origin = top-left of main column).
    pub center_x: f32,
    pub center_y: f32,
}

pub fn split_at_path(node: &DockNode, path: &[usize]) -> Option<(SplitAxis, f32)> {
    split_at_path_rec(node, path, 0)
}

fn split_at_path_rec(node: &DockNode, path: &[usize], depth: usize) -> Option<(SplitAxis, f32)> {
    match node {
        DockNode::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            if depth == path.len() {
                return Some((*axis, *ratio));
            }
            let branch = *path.get(depth)?;
            match branch {
                0 => split_at_path_rec(first, path, depth + 1),
                1 => split_at_path_rec(second, path, depth + 1),
                _ => None,
            }
        }
        DockNode::Tabs { .. } => None,
    }
}

pub fn layout_split_handles(
    node: &DockNode,
    width_px: f32,
    height_px: f32,
) -> Vec<SplitHandleLayout> {
    let mut out = Vec::new();
    layout_split_handles_rec(
        node,
        width_px,
        height_px,
        0.0,
        0.0,
        &mut Vec::new(),
        &mut out,
    );
    out
}

fn layout_split_handles_rec(
    node: &DockNode,
    w: f32,
    h: f32,
    ox: f32,
    oy: f32,
    path: &mut Vec<usize>,
    out: &mut Vec<SplitHandleLayout>,
) {
    match node {
        DockNode::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            out.push(SplitHandleLayout {
                path: path.clone(),
                axis: *axis,
                ratio: *ratio,
                center_x: match axis {
                    SplitAxis::Horizontal => ox + w * ratio,
                    SplitAxis::Vertical => ox + w * 0.5,
                },
                center_y: match axis {
                    SplitAxis::Horizontal => oy + h * 0.5,
                    SplitAxis::Vertical => oy + h * ratio,
                },
            });
            match axis {
                SplitAxis::Horizontal => {
                    let first_w = w * ratio;
                    path.push(0);
                    layout_split_handles_rec(first, first_w, h, ox, oy, path, out);
                    path.pop();
                    path.push(1);
                    layout_split_handles_rec(second, w - first_w, h, ox + first_w, oy, path, out);
                    path.pop();
                }
                SplitAxis::Vertical => {
                    let first_h = h * ratio;
                    path.push(0);
                    layout_split_handles_rec(first, w, first_h, ox, oy, path, out);
                    path.pop();
                    path.push(1);
                    layout_split_handles_rec(second, w, h - first_h, ox, oy + first_h, path, out);
                    path.pop();
                }
            }
        }
        DockNode::Tabs { .. } => {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatSessionRow {
    pub depth: usize,
    pub group_id: Option<Uuid>,
    pub profile_id: Option<ProfileId>,
    pub label: String,
    pub is_group: bool,
}

pub fn flatten_for_sidebar(
    tree: &SessionTreeModel,
    filter: &SessionSidebarFilter,
) -> Vec<FlatSessionRow> {
    let filtered = filter.filter_tree(tree);
    let mut rows = Vec::new();
    flatten_walk(&filtered.roots, 0, filter, &mut rows);
    rows
}

fn flatten_walk(
    nodes: &[SessionTreeNode],
    depth: usize,
    filter: &SessionSidebarFilter,
    out: &mut Vec<FlatSessionRow>,
) {
    for node in nodes {
        match node {
            SessionTreeNode::Group { id, name, children } => {
                out.push(FlatSessionRow {
                    depth,
                    group_id: Some(*id),
                    profile_id: None,
                    label: name.clone(),
                    is_group: true,
                });
                if !filter.is_collapsed(*id) {
                    flatten_walk(children, depth + 1, filter, out);
                }
            }
            SessionTreeNode::Profile {
                id,
                name,
                host_label,
            } => {
                out.push(FlatSessionRow {
                    depth,
                    group_id: None,
                    profile_id: Some(*id),
                    label: format!("{name} ({host_label})"),
                    is_group: false,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::dock_state::DockNode;
    use wheelterm_core::{Profile, ProfileGroup, SshTransportConfig, TransportConfig};

    #[test]
    fn sidebar_drag_clamped() {
        assert_eq!(sidebar_width_after_drag(260.0, 200.0), SIDEBAR_MAX_WIDTH_PX);
        assert_eq!(
            sidebar_width_after_drag(260.0, -200.0),
            SIDEBAR_MIN_WIDTH_PX
        );
    }

    #[test]
    fn split_drag_respects_minimum_pane_width() {
        let ratio = split_ratio_after_drag(SplitAxis::Horizontal, 400.0, 0.5, 150.0);
        assert!((400.0 * ratio) >= PANE_MIN_WIDTH_PX - 0.01);
        assert!((400.0 * (1.0 - ratio)) >= PANE_MIN_WIDTH_PX - 0.01);
    }

    #[test]
    fn split_handle_layout_single_split() {
        let node = DockNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.5,
            first: Box::new(DockNode::default()),
            second: Box::new(DockNode::default()),
        };
        let handles = layout_split_handles(&node, 400.0, 300.0);
        assert_eq!(handles.len(), 1);
        assert!((handles[0].center_x - 200.0).abs() < 0.01);
    }

    #[test]
    fn double_click_reset_path() {
        let mut node = DockNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.2,
            first: Box::new(DockNode::default()),
            second: Box::new(DockNode::default()),
        };
        reset_split_at_path(&mut node, &[]);
        match &node {
            DockNode::Split { ratio, .. } => {
                assert!((*ratio - DEFAULT_SPLIT_RATIO).abs() < f32::EPSILON)
            }
            _ => panic!("expected split"),
        }
    }

    #[test]
    fn filter_matches_host_label() {
        let gid = Uuid::new_v4();
        let tree = SessionTreeModel::rebuild(
            &[ProfileGroup {
                id: gid,
                name: "G".into(),
                parent_id: None,
                default_profile_id: None,
            }],
            &[Profile {
                schema_version: 1,
                id: Uuid::new_v4(),
                name: "prod".into(),
                group_id: Some(gid),
                transport: TransportConfig::Ssh(SshTransportConfig {
                    host: "unique-host.example".into(),
                    port: 22,
                    username: "u".into(),
                    ..Default::default()
                }),
                behavior_on_session_end: Default::default(),
            }],
        );
        let mut f = SessionSidebarFilter::default();
        f.set_query("unique-host".into());
        let filtered = f.filter_tree(&tree);
        assert_eq!(filtered.roots.len(), 1);
    }
}
