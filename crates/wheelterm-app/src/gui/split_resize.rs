//! Draggable split handles (4–6px hit zone) with double-click 50/50 reset.

use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, CursorStyle, Empty, MouseButton};

use crate::vm::{SplitAxis, SplitHandleLayout, SPLIT_HANDLE_HIT_PX};

#[derive(Debug, Clone)]
pub struct SplitDragPayload {
    pub path: Vec<usize>,
    pub axis: SplitAxis,
    pub ratio_at_press: f32,
    pub press_main: f32,
    pub span_px: f32,
}

pub fn split_resize_handle<State>(
    layout: &SplitHandleLayout,
    active: bool,
    cx: &mut gpui_kit::Context<State>,
    on_press: impl Fn(&mut State, SplitDragPayload, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
    on_drag_move: impl Fn(&mut State, f32, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
    on_drag_end: impl Fn(&mut State, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
    on_double_click: impl Fn(&mut State, Vec<usize>, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
        + Clone
        + 'static,
) -> impl IntoElement
where
    State: 'static,
{
    let theme = cx.theme();
    let path_for_press = layout.path.clone();
    let path_for_dbl = layout.path.clone();
    let ratio_at_press = layout.ratio;
    let axis = layout.axis;
    let center_x = layout.center_x;
    let center_y = layout.center_y;
    let line_color = if active { theme.primary } else { theme.border };
    let (hit_w, hit_h, cursor, line) = match axis {
        SplitAxis::Horizontal => (
            px(SPLIT_HANDLE_HIT_PX),
            px(48.),
            CursorStyle::ResizeColumn,
            div().w(px(1.)).h_full().bg(line_color),
        ),
        SplitAxis::Vertical => (
            px(48.),
            px(SPLIT_HANDLE_HIT_PX),
            CursorStyle::ResizeRow,
            div().h(px(1.)).w_full().bg(line_color),
        ),
    };
    div()
        .id(format!("split-handle-{}", path_for_press.len()))
        .absolute()
        .left(px(center_x - f32::from(SPLIT_HANDLE_HIT_PX) * 0.5))
        .top(px(center_y
            - if matches!(axis, SplitAxis::Horizontal) {
                24.
            } else {
                f32::from(SPLIT_HANDLE_HIT_PX) * 0.5
            }))
        .w(hit_w)
        .h(hit_h)
        .flex()
        .items_center()
        .justify_center()
        .cursor(cursor)
        .on_mouse_down(MouseButton::Left, {
            let on_press = on_press.clone();
            let path = path_for_press.clone();
            cx.listener(move |state, event: &gpui_kit::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let main = match axis {
                    SplitAxis::Horizontal => f32::from(event.position.x),
                    SplitAxis::Vertical => f32::from(event.position.y),
                };
                on_press(
                    state,
                    SplitDragPayload {
                        path: path.clone(),
                        axis,
                        ratio_at_press,
                        press_main: main,
                        span_px: 0.0,
                    },
                    window,
                    cx,
                );
            })
        })
        .on_double_click({
            let on_double_click = on_double_click.clone();
            cx.listener(move |state, _, window, cx| {
                on_double_click(state, path_for_dbl.clone(), window, cx);
            })
        })
        .on_drag((), |_, _, _, cx| cx.new(|_| Empty))
        .on_drag_move(cx.listener(
            move |state, event: &gpui_kit::DragMoveEvent<()>, window, cx| {
                let main = match axis {
                    SplitAxis::Horizontal => f32::from(event.event.position.x),
                    SplitAxis::Vertical => f32::from(event.event.position.y),
                };
                on_drag_move(state, main, window, cx);
            },
        ))
        .on_mouse_up(MouseButton::Left, {
            let on_drag_end = on_drag_end.clone();
            cx.listener(move |state, _, window, cx| on_drag_end(state, window, cx))
        })
        .child(line)
}
