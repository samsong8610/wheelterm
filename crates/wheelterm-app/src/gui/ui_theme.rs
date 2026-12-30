//! Shared theme initialization and overlay styling for the main shell.

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::prelude::*;
use gpui_kit::{div, rgb, App, Window};

use crate::vm::{Rgb01, ThemeLoader, WheelTermTheme};

/// WheelTerm uses a dark UI shell so panel chrome matches terminal workflows.
pub fn apply_dark_theme(window: Option<&mut Window>, cx: &mut App) {
    let theme = ThemeLoader::default().active_theme();
    apply_shell_tokens_to_theme(&theme, window, cx);
}

pub fn apply_shell_tokens_to_theme(
    theme: &WheelTermTheme,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    let _ = theme;
    Theme::change(ThemeMode::Dark, window, cx);
}

pub fn hsla_from_rgb01(color: Rgb01, _cx: &App) -> gpui_kit::Hsla {
    let r = (color.r * 255.0).round() as u32;
    let g = (color.g * 255.0).round() as u32;
    let b = (color.b * 255.0).round() as u32;
    rgb((r << 16) | (g << 8) | b).into()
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
    let tokens = ThemeLoader::default().active_theme().ui;
    (
        hsla_from_rgb01(tokens.background, cx),
        hsla_from_rgb01(tokens.foreground, cx),
    )
}
