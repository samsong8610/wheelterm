//! Vertical activity rail (Sessions / Tunnels / SFTP).

use crate::gui::chrome_tooltips::chrome_tooltip_label;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, MouseButton};

use crate::gui::chrome_icons::ACTIVITY_RAIL_ICONS;
use gpui_kit::component::ActiveTheme as _;

use crate::vm::{ActivityRailView, KeymapRegistry, ACTIVITY_RAIL_WIDTH_PX};

pub struct ActivityRail;

impl ActivityRail {
    pub fn render<State>(
        active: ActivityRailView,
        keymap: &KeymapRegistry,
        cx: &mut gpui_kit::Context<State>,
        on_select: impl Fn(&mut State, ActivityRailView, &mut gpui_kit::Window, &mut gpui_kit::Context<State>)
            + Clone
            + 'static,
    ) -> impl IntoElement
    where
        State: 'static,
    {
        let theme = cx.theme();
        let rail_bg = theme.secondary;
        let buttons = [
            (
                ActivityRailView::Sessions,
                ACTIVITY_RAIL_ICONS[0],
                "rail-sessions",
                "Sessions",
                None,
            ),
            (
                ActivityRailView::Tunnels,
                ACTIVITY_RAIL_ICONS[1],
                "rail-tunnels",
                "Tunnels",
                None,
            ),
            (
                ActivityRailView::Sftp,
                ACTIVITY_RAIL_ICONS[2],
                "rail-sftp",
                "SFTP",
                None,
            ),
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
            .border_color(theme.border)
            .children(buttons.into_iter().map(|(view, icon, id, name, shortcut)| {
                let is_active = active == view;
                let tip = chrome_tooltip_label(keymap, name, shortcut);
                div()
                    .id(id)
                    .w_full()
                    .h(px(44.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(if is_active { theme.primary } else { rail_bg })
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .child(Icon::new(icon).text_color(if is_active {
                        theme.primary_foreground
                    } else {
                        theme.muted_foreground
                    }))
                    .on_mouse_down(MouseButton::Left, {
                        let on_select = on_select.clone();
                        cx.listener(move |state, _, window, cx| on_select(state, view, window, cx))
                    })
            }))
    }
}
