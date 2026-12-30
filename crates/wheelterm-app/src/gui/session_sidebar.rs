//! Left profile / group tree panel.

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, Window,
};

use super::ui_theme::panel_surface;
use wheelterm_core::ProfileId;

use crate::vm::{SessionTreeModel, SessionTreeNode};

#[derive(Debug, Clone)]
pub enum SidebarAction {
    OpenProfile(ProfileId),
    NewMultiplexedShell(ProfileId),
    EditProfile(ProfileId),
    DeleteProfile(ProfileId),
    NewProfile,
    NewSerialProfile,
    NewLocalShellProfile,
}

pub struct SessionSidebar {
    focus: FocusHandle,
    tree: SessionTreeModel,
    selected: Option<ProfileId>,
    status: String,
    pending_action: Option<SidebarAction>,
    flat_rows: Vec<(usize, SidebarRow)>,
}

#[derive(Clone)]
enum SidebarRow {
    Group(String),
    Profile { id: ProfileId, label: String },
}

impl SessionSidebar {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            tree: SessionTreeModel::default(),
            selected: None,
            status: String::new(),
            pending_action: None,
            flat_rows: Vec::new(),
        }
    }

    pub fn set_tree(&mut self, tree: SessionTreeModel) {
        self.flat_rows.clear();
        flatten(&tree.roots, 0, &mut self.flat_rows);
        self.tree = tree;
    }

    pub fn take_action(&mut self) -> Option<SidebarAction> {
        self.pending_action.take()
    }

    fn click_profile(&mut self, id: ProfileId, cx: &mut Context<Self>) {
        self.selected = Some(id);
        self.pending_action = Some(SidebarAction::OpenProfile(id));
        cx.notify();
    }
}

fn flatten(nodes: &[SessionTreeNode], depth: usize, out: &mut Vec<(usize, SidebarRow)>) {
    for node in nodes {
        match node {
            SessionTreeNode::Group { name, children, .. } => {
                out.push((depth, SidebarRow::Group(name.clone())));
                flatten(children, depth + 1, out);
            }
            SessionTreeNode::Profile {
                id,
                name,
                host_label,
            } => {
                out.push((
                    depth,
                    SidebarRow::Profile {
                        id: *id,
                        label: format!("{name} ({host_label})"),
                    },
                ));
            }
        }
    }
}

impl BasePanel for SessionSidebar {
    fn panel_name(&self) -> &'static str {
        "sessions"
    }
}

impl Panel for SessionSidebar {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "Sessions"
    }

    fn zoom_control(&self, _: &App) -> Option<PanelControl> {
        None
    }
}

impl EventEmitter<PanelEvent> for SessionSidebar {}
impl Focusable for SessionSidebar {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SessionSidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.flat_rows.clone();
        let (bg, fg) = panel_surface(cx);
        div()
            .id("session-sidebar")
            .size_full()
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .bg(bg)
            .text_color(fg)
            .text_size(px(13.))
            .track_focus(&self.focus)
            .child(
                div()
                    .id("new-profile")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pending_action = Some(SidebarAction::NewProfile);
                        cx.notify();
                    }))
                    .child("+ New SSH Profile"),
            )
            .child(
                div()
                    .id("new-serial-profile")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pending_action = Some(SidebarAction::NewSerialProfile);
                        cx.notify();
                    }))
                    .child("+ New Serial Profile"),
            )
            .child(
                div()
                    .id("new-local-profile")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pending_action = Some(SidebarAction::NewLocalShellProfile);
                        cx.notify();
                    }))
                    .child("+ New Local Shell Profile"),
            )
            .when(self.selected.is_some(), |el| {
                let pid = self.selected.unwrap();
                el.child(
                    div()
                        .id("multiplex")
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.pending_action = Some(SidebarAction::NewMultiplexedShell(pid));
                            cx.notify();
                        }))
                        .child("New multiplexed shell"),
                )
                .child(
                    div()
                        .id("edit-profile")
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.pending_action = Some(SidebarAction::EditProfile(pid));
                            cx.notify();
                        }))
                        .child("Edit profile"),
                )
                .child(
                    div()
                        .id("delete-profile")
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.pending_action = Some(SidebarAction::DeleteProfile(pid));
                            cx.notify();
                        }))
                        .child("Delete profile"),
                )
            })
            .children(rows.into_iter().map(|(depth, row)| {
                let pad = (depth * 12) as f32;
                match row {
                    SidebarRow::Group(name) => div()
                        .id(format!("group-{name}"))
                        .ml(px(pad))
                        .text_color(cx.theme().link)
                        .child(format!("▸ {name}")),
                    SidebarRow::Profile { id, label } => div()
                        .id(format!("profile-{id}"))
                        .ml(px(pad))
                        .cursor_pointer()
                        .py(px(2.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.click_profile(id, cx);
                        }))
                        .child(label),
                }
            }))
            .when(!self.status.is_empty(), |el| el.child(self.status.clone()))
    }
}
