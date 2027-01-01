//! Shared theme initialization and overlay styling for the main shell.

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, App, Window};

use crate::vm::{
    ModalStackInputs, ResolvedTheme, Rgb01, MODAL_CARD_RADIUS_PX, MODAL_SCRIM_OPACITY,
};

pub fn hsla_from_rgb01(color: Rgb01) -> gpui_kit::Hsla {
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
    let ui = &theme.ui;
    let background = hsla_from_rgb01(ui.background);
    let foreground = hsla_from_rgb01(ui.foreground);
    let muted_foreground = hsla_from_rgb01(ui.muted_foreground);
    let border = hsla_from_rgb01(ui.border);
    let primary = hsla_from_rgb01(ui.primary);
    let primary_foreground = hsla_from_rgb01(ui.primary_foreground);
    let secondary = hsla_from_rgb01(ui.secondary);
    let secondary_foreground = hsla_from_rgb01(ui.secondary_foreground);
    let popover = hsla_from_rgb01(ui.popover);
    let accent = hsla_from_rgb01(ui.toolbar_button_hover);
    let button_hover = hsla_from_rgb01(ui.toolbar_button_hover);
    let button_active = hsla_from_rgb01(ui.toolbar_button_active);
    Theme::change(mode, window, cx);
    Theme::update(cx, |t| {
        t.background = background;
        t.foreground = foreground;
        t.muted_foreground = muted_foreground;
        t.border = border;
        t.primary = primary;
        t.primary_foreground = primary_foreground;
        t.secondary = secondary;
        t.secondary_foreground = secondary_foreground;
        t.popover = popover;
        t.popover_foreground = foreground;
        t.accent = accent;
        t.accent_foreground = foreground;
        t.link = primary;
        t.button_hover = button_hover;
        t.button_active = button_active;
        t.scrollbar = border;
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

pub fn panel_surface_from_theme(theme: &ResolvedTheme) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    (
        hsla_from_rgb01(theme.ui.background),
        hsla_from_rgb01(theme.ui.foreground),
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
    profile_form: bool,
    delete_profile_confirm: bool,
    tunnel_form: bool,
    settings: bool,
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
        profile_form,
        delete_profile_confirm,
        tunnel_form,
        settings,
    }
}
