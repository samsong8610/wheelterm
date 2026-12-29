//! Command palette overlay (Ctrl+Shift+P).

use gpui_kit::prelude::*;
use gpui_kit::{div, rgb};

use crate::vm::CommandPalette;

pub fn render_command_palette(palette: &CommandPalette) -> Option<impl IntoElement> {
    if !palette.open {
        return None;
    }
    let matches = palette.filtered_indices();
    let selected = palette.selected;
    let query = palette.query.clone();
    let lines: Vec<String> = matches
        .iter()
        .filter_map(|(idx, _)| palette.entries.get(*idx).map(|e| e.label.to_string()))
        .collect();

    Some(
        div()
            .absolute()
            .top_20()
            .left_1_4()
            .w_1_2()
            .p_3()
            .bg(rgb(0x2a2a2a))
            .border_1()
            .border_color(rgb(0x555555))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_color(rgb(0xffffff))
                    .child(format!("Command Palette — {query}")),
            )
            .children(lines.into_iter().enumerate().map(|(i, label)| {
                let bg = if i == selected {
                    rgb(0x3d5a80)
                } else {
                    rgb(0x333333)
                };
                div().bg(bg).p_1().child(label)
            })),
    )
}
