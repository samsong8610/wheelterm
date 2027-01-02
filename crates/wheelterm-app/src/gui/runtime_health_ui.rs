//! Runtime health modal (headless snapshot rendered in GUI).

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, Context};

use crate::operability::RuntimeHealthSnapshot;

use super::ui_theme::{modal_card_surface, primary_button_surface, unified_modal_root};

pub fn render_runtime_health_modal(
    open: bool,
    snapshot: &RuntimeHealthSnapshot,
    cx: &mut Context<crate::gui::AppState>,
) -> Option<impl IntoElement> {
    if !open {
        return None;
    }
    let (card_bg, card_border, card_fg) = modal_card_surface(cx);
    let (primary_bg, primary_fg) = primary_button_surface(cx);
    Some(unified_modal_root(
        div()
            .id("runtime-health-modal")
            .p_4()
            .w(px(520.))
            .max_h(px(420.))
            .overflow_y_scrollbar()
            .bg(card_bg)
            .border_1()
            .border_color(card_border)
            .text_color(card_fg)
            .flex()
            .flex_col()
            .gap_2()
            .child("Runtime health")
            .children(
                snapshot
                    .lines_for_display()
                    .into_iter()
                    .map(|line| div().child(line)),
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .items_center()
                    .justify_end()
                    .mt_2()
                    .child(
                        div()
                            .id("runtime-health-close")
                            .cursor_pointer()
                            .px_2()
                            .py_1()
                            .bg(primary_bg)
                            .text_color(primary_fg)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.health_modal_open = false;
                                cx.notify();
                            }))
                            .child("Close"),
                    ),
            ),
        cx,
    ))
}
