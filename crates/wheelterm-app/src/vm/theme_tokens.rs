//! Dual-layer theme tokens: UI shell semantics + 16-color ANSI palette.

use serde::{Deserialize, Serialize};

/// RGB components in 0.0–1.0 (sRGB-ish linear for GPUI mapping).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rgb01 {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb01 {
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: u32) -> Self {
        let r = ((hex >> 16) & 0xff) as f32 / 255.0;
        let g = ((hex >> 8) & 0xff) as f32 / 255.0;
        let b = (hex & 0xff) as f32 / 255.0;
        Self { r, g, b }
    }
}

/// Semantic colors for menus, toolbars, sidebars, status bar, modals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiShellTokens {
    pub background: Rgb01,
    pub foreground: Rgb01,
    pub muted_foreground: Rgb01,
    pub border: Rgb01,
    pub primary: Rgb01,
    pub primary_foreground: Rgb01,
    pub secondary: Rgb01,
    pub secondary_foreground: Rgb01,
    pub popover: Rgb01,
    pub toolbar_button_hover: Rgb01,
    pub toolbar_button_active: Rgb01,
    pub activity_rail: Rgb01,
    pub activity_rail_active: Rgb01,
    pub status_bar: Rgb01,
    pub status_bar_foreground: Rgb01,
    pub split_handle: Rgb01,
    pub accent_indicator: Rgb01,
}

/// Standard 16 ANSI colors for terminal rendering (normal + bright).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnsiPalette {
    pub black: Rgb01,
    pub red: Rgb01,
    pub green: Rgb01,
    pub yellow: Rgb01,
    pub blue: Rgb01,
    pub magenta: Rgb01,
    pub cyan: Rgb01,
    pub white: Rgb01,
    pub bright_black: Rgb01,
    pub bright_red: Rgb01,
    pub bright_green: Rgb01,
    pub bright_yellow: Rgb01,
    pub bright_blue: Rgb01,
    pub bright_magenta: Rgb01,
    pub bright_cyan: Rgb01,
    pub bright_white: Rgb01,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WheelTermTheme {
    pub id: &'static str,
    pub display_name: &'static str,
    pub ui: UiShellTokens,
    pub ansi: AnsiPalette,
}

impl WheelTermTheme {
    pub fn wheelterm_dark() -> Self {
        WheelTermTheme {
            id: "wheelterm-dark",
            display_name: "WheelTerm Dark",
            ui: UiShellTokens {
                background: Rgb01::from_hex(0x1e1e1e),
                foreground: Rgb01::from_hex(0xcccccc),
                muted_foreground: Rgb01::from_hex(0x858585),
                border: Rgb01::from_hex(0x3c3c3c),
                primary: Rgb01::from_hex(0x0e639c),
                primary_foreground: Rgb01::from_hex(0xffffff),
                secondary: Rgb01::from_hex(0x252526),
                secondary_foreground: Rgb01::from_hex(0xcccccc),
                popover: Rgb01::from_hex(0x252526),
                toolbar_button_hover: Rgb01::from_hex(0x2a2d2e),
                toolbar_button_active: Rgb01::from_hex(0x094771),
                activity_rail: Rgb01::from_hex(0x333333),
                activity_rail_active: Rgb01::from_hex(0xffffff),
                status_bar: Rgb01::from_hex(0x007acc),
                status_bar_foreground: Rgb01::from_hex(0xffffff),
                split_handle: Rgb01::from_hex(0x3c3c3c),
                accent_indicator: Rgb01::from_hex(0x0e639c),
            },
            ansi: AnsiPalette {
                black: Rgb01::from_hex(0x000000),
                red: Rgb01::from_hex(0xcd3131),
                green: Rgb01::from_hex(0x0dbc79),
                yellow: Rgb01::from_hex(0xe5e510),
                blue: Rgb01::from_hex(0x2472c8),
                magenta: Rgb01::from_hex(0xbc3fbc),
                cyan: Rgb01::from_hex(0x11a8cd),
                white: Rgb01::from_hex(0xe5e5e5),
                bright_black: Rgb01::from_hex(0x666666),
                bright_red: Rgb01::from_hex(0xf14c4c),
                bright_green: Rgb01::from_hex(0x23d18b),
                bright_yellow: Rgb01::from_hex(0xf5f543),
                bright_blue: Rgb01::from_hex(0x3b8eea),
                bright_magenta: Rgb01::from_hex(0xd670d6),
                bright_cyan: Rgb01::from_hex(0x29b8db),
                bright_white: Rgb01::from_hex(0xffffff),
            },
        }
    }
}

/// Placeholder for U3 external JSON/TOML theme loading.
#[derive(Debug, Default)]
pub struct ThemeLoader {
    pub custom_path: Option<String>,
}

impl ThemeLoader {
    pub fn active_theme(&self) -> WheelTermTheme {
        let _ = self.custom_path.as_deref();
        WheelTermTheme::wheelterm_dark()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheelterm_dark_has_full_ui_and_ansi_sets() {
        let theme = WheelTermTheme::wheelterm_dark();
        assert_eq!(theme.id, "wheelterm-dark");
        assert_eq!(theme.ui.background, Rgb01::from_hex(0x1e1e1e));
        assert_eq!(theme.ansi.red, Rgb01::from_hex(0xcd3131));
        assert_eq!(theme.ansi.bright_white, Rgb01::from_hex(0xffffff));
    }

    #[test]
    fn theme_loader_defaults_to_wheelterm_dark_until_u3() {
        let loader = ThemeLoader::default();
        assert_eq!(loader.active_theme().display_name, "WheelTerm Dark");
    }
}
