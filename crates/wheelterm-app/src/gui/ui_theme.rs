//! Shared theme initialization and overlay styling for the main shell.

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::prelude::*;
use gpui_kit::{div, App, Window};

/// WheelTerm uses a dark UI shell so panel chrome matches terminal workflows.
pub fn apply_dark_theme(window: Option<&mut Window>, cx: &mut App) {
    Theme::change(ThemeMode::Dark, window, cx);
}

/// Full-window modal scrim that blocks interaction with the dock underneath.
pub fn modal_scrim(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .absolute()
        .inset_0()
        .occlude()
        .bg(theme.background.opacity(0.82))
}

pub fn modal_card_surface(cx: &App) -> (gpui_kit::Hsla, gpui_kit::Hsla, gpui_kit::Hsla) {
    let theme = cx.theme();
    (theme.popover, theme.border, theme.foreground)
}

pub fn primary_button_surface(cx: &App) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    let theme = cx.theme();
    (theme.primary, theme.primary_foreground)
}

pub fn secondary_button_surface(cx: &App) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    let theme = cx.theme();
    (theme.border, theme.muted_foreground)
}

pub fn panel_surface(cx: &App) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    let theme = cx.theme();
    (theme.background, theme.foreground)
}
