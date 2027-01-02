//! Draggable sidebar width handle (4–6px hit zone).

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, CursorStyle, Empty, MouseButton};

use crate::vm::SPLIT_HANDLE_HIT_PX;

#[derive(Debug, Clone, Copy)]
pub struct SidebarDragPayload {
    pub width_at_press: f32,
    pub press_x: f32,
}

pub fn sidebar_resize_handle<State>(
    active: bool,
    cx: &mut gpui_kit::Context<State>,
    on_press: impl Fn(&mut State, SidebarDragPayload, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
    on_drag_move: impl Fn(&mut State, f32, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
    on_drag_end: impl Fn(&mut State, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
) -> impl IntoElement
where
    State: 'static,
{
    let theme = cx.theme();
    let line_color = if active { theme.primary } else { theme.border };
    div()
        .id("sidebar-resize-handle")
        .flex_shrink_0()
        .w(px(SPLIT_HANDLE_HIT_PX))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor(CursorStyle::ResizeColumn)
        .on_mouse_down(MouseButton::Left, {
            let on_press = on_press.clone();
            cx.listener(move |state, event: &gpui_kit::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                on_press(
                    state,
                    SidebarDragPayload {
                        width_at_press: 0.0,
                        press_x: f32::from(event.position.x),
                    },
                    window,
                    cx,
                );
            })
        })
        .on_drag((), |_, _, _, cx| cx.new(|_| Empty))
        .on_drag_move(cx.listener(
            move |state, event: &gpui_kit::DragMoveEvent<()>, window, cx| {
                on_drag_move(state, f32::from(event.event.position.x), window, cx);
            },
        ))
        .on_mouse_up(MouseButton::Left, {
            let on_drag_end = on_drag_end.clone();
            cx.listener(move |state, _, window, cx| on_drag_end(state, window, cx))
        })
        .child(div().w(px(1.)).h_full().bg(line_color))
}
