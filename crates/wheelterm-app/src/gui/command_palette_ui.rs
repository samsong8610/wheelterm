//! Command palette overlay (Ctrl+Shift+P).

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App};

use crate::vm::CommandPalette;

use super::ui_theme::{modal_card_surface, unified_modal_root};

pub fn render_command_palette(palette: &CommandPalette, cx: &App) -> Option<impl IntoElement> {
    if !palette.open {
        return None;
    }
    let theme = cx.theme();
    let matches = palette.filtered_indices();
    let selected = palette.selected;
    let query = palette.query.clone();
    let lines: Vec<String> = matches
        .iter()
        .filter_map(|(idx, _)| palette.entries.get(*idx).map(|e| e.label.to_string()))
        .collect();
    let (card_bg, card_border, card_fg) = modal_card_surface(cx);

    Some(unified_modal_root(
        div()
            .w(px(560.))
            .max_h(px(360.))
            .p_3()
            .bg(card_bg)
            .border_1()
            .border_color(card_border)
            .text_color(card_fg)
            .flex()
            .flex_col()
            .gap_2()
            .overflow_hidden()
            .child(
                div()
                    .flex_shrink_0()
                    .child(format!("Command Palette — {query}")),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scrollbar()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(lines.into_iter().enumerate().map(|(i, label)| {
                        let bg = if i == selected {
                            theme.primary
                        } else {
                            theme.secondary
                        };
                        let fg = if i == selected {
                            theme.primary_foreground
                        } else {
                            theme.secondary_foreground
                        };
                        div()
                            .flex_shrink_0()
                            .bg(bg)
                            .text_color(fg)
                            .p_1()
                            .rounded(px(2.))
                            .child(label)
                    })),
            ),
        cx,
    ))
}
