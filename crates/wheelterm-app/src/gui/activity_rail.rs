//! Vertical activity rail (Sessions / Tunnels / SFTP).

use gpui_kit::prelude::*;
use gpui_kit::{div, px, MouseButton};

use crate::vm::{ActivityRailView, WheelTermTheme, ACTIVITY_RAIL_WIDTH_PX};

pub struct ActivityRail;

impl ActivityRail {
    pub fn render<State>(
        active: ActivityRailView,
        cx: &mut gpui_kit::Context<State>,
        on_select: impl Fn(&mut State, ActivityRailView, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
            + Clone
            + 'static,
    ) -> impl IntoElement
    where
        State: 'static,
    {
        let tokens = WheelTermTheme::wheelterm_dark().ui;
        let rail_bg = token_bg(tokens.activity_rail, cx);
        let buttons = [
            (ActivityRailView::Sessions, "S", "Sessions"),
            (ActivityRailView::Tunnels, "T", "Tunnels"),
            (ActivityRailView::Sftp, "F", "SFTP"),
        ];
        div()
            .id("activity-rail")
            .flex_shrink_0()
            .w(px(ACTIVITY_RAIL_WIDTH_PX))
            .h_full()
            .flex()
            .flex_col()
            .bg(rail_bg)
            .border_r_1()
            .border_color(token_bg(tokens.border, cx))
            .children(buttons.into_iter().map(|(view, glyph, _tip)| {
                let is_active = active == view;
                let id = match view {
                    ActivityRailView::Sessions => "rail-sessions",
                    ActivityRailView::Tunnels => "rail-tunnels",
                    ActivityRailView::Sftp => "rail-sftp",
                };
                div()
                    .id(id)
                    .w_full()
                    .h(px(44.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .cursor_pointer()
                    .bg(if is_active {
                        token_bg(tokens.primary, cx)
                    } else {
                        rail_bg
                    })
                    .text_color(if is_active {
                        token_bg(tokens.primary_foreground, cx)
                    } else {
                        token_bg(tokens.muted_foreground, cx)
                    })
                    .on_mouse_down(MouseButton::Left, {
                        let on_select = on_select.clone();
                        cx.listener(move |state, _, window, cx| on_select(state, view, window, cx))
                    })
                    .child(glyph)
            }))
    }
}

fn token_bg(token: crate::vm::Rgb01, cx: &gpui_kit::App) -> gpui_kit::Hsla {
    super::ui_theme::hsla_from_rgb01(token, cx)
}
