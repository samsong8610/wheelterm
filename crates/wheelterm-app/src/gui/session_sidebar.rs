//! Left profile / group tree panel.

use gpui_kit::component::dock::{BasePanel, Panel, PanelControl, PanelEvent};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, App, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseButton, Window,
};

use super::ui_theme::panel_surface;
use crate::vm::{
    flatten_for_sidebar, FlatSessionRow, SessionSidebarFilter, SessionTreeModel, SessionTreeNode,
};
use uuid::Uuid;
use wheelterm_core::ProfileId;

#[derive(Debug, Clone)]
pub enum SidebarAction {
    OpenProfile(ProfileId),
    NewMultiplexedShell(ProfileId),
    EditProfile(ProfileId),
    DeleteProfile(ProfileId),
    DuplicateProfile(ProfileId),
    NewProfile,
    NewProfileInGroup(Uuid),
    NewSerialProfile,
    NewLocalShellProfile,
    ExpandAllGroups,
    CollapseAllGroups,
    ToggleGroup(Uuid),
}

#[derive(Debug, Clone)]
pub enum SidebarContextRequest {
    Profile(ProfileId, (f32, f32)),
    Group(Uuid, (f32, f32)),
    Blank((f32, f32)),
}

pub struct SessionSidebar {
    focus: FocusHandle,
    tree: SessionTreeModel,
    filter: SessionSidebarFilter,
    search_input: Entity<InputState>,
    selected: Option<ProfileId>,
    pending_action: Option<SidebarAction>,
    pending_context: Option<SidebarContextRequest>,
}

impl SessionSidebar {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            tree: SessionTreeModel::default(),
            filter: SessionSidebarFilter::default(),
            search_input: cx.new(|cx| InputState::new(window, cx)),
            selected: None,
            pending_action: None,
            pending_context: None,
        }
    }

    pub fn set_tree(&mut self, tree: SessionTreeModel) {
        self.tree = tree;
    }

    pub fn take_action(&mut self) -> Option<SidebarAction> {
        self.pending_action.take()
    }

    pub fn take_context_request(&mut self) -> Option<SidebarContextRequest> {
        self.pending_context.take()
    }

    pub fn filter_mut(&mut self) -> &mut SessionSidebarFilter {
        &mut self.filter
    }

    pub fn tree_snapshot(&self) -> SessionTreeModel {
        self.tree.clone()
    }

    fn sync_search_from_input(&mut self, cx: &App) {
        let q = self.search_input.read(cx).value().to_string();
        self.filter.set_query(q);
    }

    fn click_profile(&mut self, id: ProfileId, cx: &mut Context<Self>) {
        self.selected = Some(id);
        self.pending_action = Some(SidebarAction::OpenProfile(id));
        cx.notify();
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_search_from_input(cx);
        let rows = flatten_for_sidebar(&self.tree, &self.filter);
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
                    .id("session-search")
                    .child(Input::new(&self.search_input)),
            )
            .child(
                div()
                    .id("session-quick-new")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .py_1()
                    .child(quick_new_row(
                        "sidebar-new-ssh",
                        "+ New SSH Profile",
                        SidebarAction::NewProfile,
                        cx,
                    ))
                    .child(quick_new_row(
                        "sidebar-new-serial",
                        "+ New Serial Profile",
                        SidebarAction::NewSerialProfile,
                        cx,
                    ))
                    .child(quick_new_row(
                        "sidebar-new-local",
                        "+ New Local Shell Profile",
                        SidebarAction::NewLocalShellProfile,
                        cx,
                    )),
            )
            .children(rows.into_iter().map(|row| {
                let collapsed = row
                    .group_id
                    .map(|g| self.filter.is_collapsed(g))
                    .unwrap_or(false);
                render_row(row, collapsed, cx)
            }))
            .child(
                div()
                    .id("session-tree-blank")
                    .flex_1()
                    .min_h(px(48.))
                    .on_mouse_down(MouseButton::Right, {
                        cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.pending_context = Some(SidebarContextRequest::Blank((
                                f32::from(event.position.x),
                                f32::from(event.position.y),
                            )));
                            cx.notify();
                        })
                    }),
            )
    }
}

fn quick_new_row(
    id: &'static str,
    label: &'static str,
    action: SidebarAction,
    cx: &mut Context<SessionSidebar>,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .py(px(3.))
        .text_size(px(12.))
        .text_color(cx.theme().link)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.pending_action = Some(action.clone());
            cx.notify();
        }))
        .child(label)
}

fn render_row(
    row: FlatSessionRow,
    group_collapsed: bool,
    cx: &mut Context<SessionSidebar>,
) -> impl IntoElement {
    let pad = (row.depth * 12) as f32;
    if row.is_group {
        let gid = row.group_id.expect("group row");
        let collapsed = group_collapsed;
        let chevron = if collapsed { "▸" } else { "▾" };
        div()
            .id(format!("group-{gid}"))
            .ml(px(pad))
            .cursor_pointer()
            .text_color(cx.theme().link)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.pending_action = Some(SidebarAction::ToggleGroup(gid));
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, {
                cx.listener(move |this, event: &gpui_kit::MouseDownEvent, _, cx| {
                    this.pending_context = Some(SidebarContextRequest::Group(
                        gid,
                        (f32::from(event.position.x), f32::from(event.position.y)),
                    ));
                    cx.notify();
                })
            })
            .child(format!("{chevron} {}", row.label))
    } else {
        let pid = row.profile_id.expect("profile row");
        div()
            .id(format!("profile-{pid}"))
            .ml(px(pad))
            .cursor_pointer()
            .py(px(2.))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.click_profile(pid, cx);
            }))
            .on_mouse_down(MouseButton::Right, {
                cx.listener(move |this, event: &gpui_kit::MouseDownEvent, _, cx| {
                    this.pending_context = Some(SidebarContextRequest::Profile(
                        pid,
                        (f32::from(event.position.x), f32::from(event.position.y)),
                    ));
                    cx.notify();
                })
            })
            .child(row.label)
    }
}
