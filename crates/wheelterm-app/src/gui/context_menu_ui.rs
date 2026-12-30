//! High-contrast dark context menu overlay.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, MouseButton};

use crate::vm::{ContextMenuActionId, ContextMenuItem};

#[derive(Debug, Clone)]
pub struct OpenContextMenu {
    pub origin_px: (f32, f32),
    pub items: Vec<ContextMenuItem>,
    pub surface: crate::vm::ContextMenuSurface,
}

pub fn render_context_menu<State>(
    menu: Option<&OpenContextMenu>,
    cx: &mut gpui_kit::Context<State>,
    on_pick: impl Fn(&mut State, ContextMenuActionId, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
    on_dismiss: impl Fn(&mut State, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
) -> Option<impl IntoElement>
where
    State: 'static,
{
    let menu = menu?;
    let theme = cx.theme();
    let (left, top) = menu.origin_px;
    Some(
        div()
            .id("context-menu-dismiss")
            .absolute()
            .inset_0()
            .bg(gpui_kit::hsla(0., 0., 0., 0.35))
            .on_mouse_down(MouseButton::Left, {
                let on_dismiss = on_dismiss.clone();
                cx.listener(move |state, _, window, cx| on_dismiss(state, window, cx))
            })
            .child(
                div()
                    .id("context-menu-panel")
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .min_w(px(220.))
                    .bg(theme.popover)
                    .border_1()
                    .border_color(theme.border)
                    .text_color(theme.foreground)
                    .shadow_md()
                    .py_1()
                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                    .children(menu.items.iter().enumerate().map(|(idx, item)| {
                        let action = item.id;
                        let enabled = item.enabled;
                        let hint = item.shortcut_hint.clone();
                        div()
                            .id(format!("ctx-item-{idx}"))
                            .flex()
                            .justify_between()
                            .gap_4()
                            .px_3()
                            .py_1()
                            .cursor_pointer()
                            .opacity(if enabled { 1.0 } else { 0.45 })
                            .when(enabled, |el| {
                                el.hover(|s| s.bg(theme.secondary)).on_mouse_down(
                                    MouseButton::Left,
                                    {
                                        let on_pick = on_pick.clone();
                                        cx.listener(move |state, _, window, cx| {
                                            on_pick(state, action, window, cx);
                                        })
                                    },
                                )
                            })
                            .child(item.label)
                            .when_some(hint, |el, h| {
                                el.child(div().text_color(theme.muted_foreground).child(h))
                            })
                    })),
            ),
    )
}
