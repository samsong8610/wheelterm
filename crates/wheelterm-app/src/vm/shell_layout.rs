//! Headless layout constants and ratios for the main GPUI shell.

use super::shell_chrome::{ACTIVITY_RAIL_WIDTH_PX, SIDEBAR_DEFAULT_WIDTH_PX};

/// Total default width of activity rail + sidebar column.
pub const SIDE_RAIL_WIDTH_PX: f32 = ACTIVITY_RAIL_WIDTH_PX + SIDEBAR_DEFAULT_WIDTH_PX;

/// Fixed height reserved for the bottom status bar.
pub const STATUS_BAR_HEIGHT_PX: f32 = 28.0;

/// Minimum share of horizontal space for the main terminal column at 1280px reference width.
pub const MIN_MAIN_AREA_FRACTION: f32 = 0.70;

/// Fraction of window width allocated to the main workspace column when the rail uses the default width.
pub fn main_area_fraction(window_width_px: f32) -> f32 {
    if window_width_px <= 0.0 {
        return 1.0;
    }
    let rail = SIDE_RAIL_WIDTH_PX.min(window_width_px);
    (window_width_px - rail) / window_width_px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_area_gets_at_least_seventy_percent_at_1280() {
        let frac = main_area_fraction(1280.0);
        assert!(
            frac >= MIN_MAIN_AREA_FRACTION,
            "expected >= {MIN_MAIN_AREA_FRACTION}, got {frac}"
        );
    }

    #[test]
    fn side_rail_width_matches_activity_plus_sidebar_default() {
        assert_eq!(
            SIDE_RAIL_WIDTH_PX,
            ACTIVITY_RAIL_WIDTH_PX + SIDEBAR_DEFAULT_WIDTH_PX
        );
    }
}
