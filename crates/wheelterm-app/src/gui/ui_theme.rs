//! Shared theme initialization and overlay styling for the main shell.

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, Window};

use crate::vm::{
    ModalStackInputs, ResolvedTheme, Rgb01, MODAL_CARD_RADIUS_PX, MODAL_SCRIM_OPACITY,
};

pub fn hsla_from_rgb01(color: Rgb01, _cx: &App) -> gpui_kit::Hsla {
    let r = (color.r * 255.0).round() as u32;
    let g = (color.g * 255.0).round() as u32;
    let b = (color.b * 255.0).round() as u32;
    gpui_kit::rgb((r << 16) | (g << 8) | b).into()
}

pub fn apply_resolved_theme(theme: &ResolvedTheme, window: Option<&mut Window>, cx: &mut App) {
    let mode = if theme.is_light {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    Theme::change(mode, window, cx);
    Theme::update(cx, |t| {
        let ui = &theme.ui;
        t.background = hsla_from_rgb01(ui.background, cx);
        t.foreground = hsla_from_rgb01(ui.foreground, cx);
        t.muted_foreground = hsla_from_rgb01(ui.muted_foreground, cx);
        t.border = hsla_from_rgb01(ui.border, cx);
        t.primary = hsla_from_rgb01(ui.primary, cx);
        t.primary_foreground = hsla_from_rgb01(ui.primary_foreground, cx);
        t.secondary = hsla_from_rgb01(ui.secondary, cx);
        t.secondary_foreground = hsla_from_rgb01(ui.secondary_foreground, cx);
        t.popover = hsla_from_rgb01(ui.popover, cx);
        t.popover_foreground = hsla_from_rgb01(ui.foreground, cx);
        t.accent = hsla_from_rgb01(ui.toolbar_button_hover, cx);
        t.accent_foreground = hsla_from_rgb01(ui.foreground, cx);
        t.link = hsla_from_rgb01(ui.primary, cx);
        t.button_hover = hsla_from_rgb01(ui.toolbar_button_hover, cx);
        t.button_active = hsla_from_rgb01(ui.toolbar_button_active, cx);
        t.scrollbar = hsla_from_rgb01(ui.border, cx);
    });
}

/// Full-window modal scrim that blocks interaction with the dock underneath.
pub fn modal_scrim(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .absolute()
        .inset_0()
        .occlude()
        .bg(theme.background.opacity(MODAL_SCRIM_OPACITY))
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

pub fn panel_surface_from_theme(
    theme: &ResolvedTheme,
    cx: &App,
) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    (
        hsla_from_rgb01(theme.ui.background, cx),
        hsla_from_rgb01(theme.ui.foreground, cx),
    )
}

/// Centered modal card inside a full-window scrim (shared by security / palette / health overlays).
pub fn unified_modal_root<Card>(card: Card, cx: &App) -> impl IntoElement
where
    Card: IntoElement,
{
    div().absolute().inset_0().child(modal_scrim(cx)).child(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(div().rounded(px(MODAL_CARD_RADIUS_PX)).child(card)),
    )
}

pub fn modal_stack_inputs_from_app(
    vault_setup: bool,
    lock_screen: bool,
    lock_esc_blocked: bool,
    change_password_open: bool,
    host_key: bool,
    paste_confirm: bool,
    command_palette: bool,
    runtime_health: bool,
) -> ModalStackInputs {
    ModalStackInputs {
        vault_setup,
        lock_screen,
        lock_screen_esc_blocked: lock_esc_blocked,
        change_vault_password: change_password_open,
        host_key,
        paste_confirm,
        command_palette,
        runtime_health,
    }
}
