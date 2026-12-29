//! Runtime health modal (headless snapshot rendered in GUI).

use gpui_kit::prelude::*;
use gpui_kit::{div, px, rgb, Context};

use crate::operability::RuntimeHealthSnapshot;

pub fn render_runtime_health_modal(
    open: bool,
    snapshot: &RuntimeHealthSnapshot,
    cx: &mut Context<crate::gui::AppState>,
) -> Option<impl IntoElement> {
    if !open {
        return None;
    }
    Some(
        div()
            .id("runtime-health-modal")
            .absolute()
            .top(px(72.))
            .left(px(96.))
            .p_4()
            .bg(rgb(0x252526))
            .border_1()
            .border_color(rgb(0x555555))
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
                    .id("runtime-health-close")
                    .cursor_pointer()
                    .mt_2()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.health_modal_open = false;
                        cx.notify();
                    }))
                    .child("Close"),
            ),
    )
}
