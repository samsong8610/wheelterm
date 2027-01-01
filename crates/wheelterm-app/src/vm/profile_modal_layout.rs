//! Layout budgets for the unified profile modal (headless constants for tests).

/// Outer card width — wide enough for two comfortable field columns.
pub const PROFILE_MODAL_WIDTH_PX: f32 = 560.0;
/// Scrollable body max height; header + footer stay fixed outside this region.
pub const PROFILE_MODAL_SCROLL_MAX_HEIGHT_PX: f32 = 420.0;
/// Approximate fixed chrome (title block + footer actions) inside the card.
pub const PROFILE_MODAL_FIXED_CHROME_PX: f32 = 120.0;

/// Total vertical budget of the modal card (scroll + fixed chrome).
#[inline]
pub fn profile_modal_total_height_px() -> f32 {
    PROFILE_MODAL_SCROLL_MAX_HEIGHT_PX + PROFILE_MODAL_FIXED_CHROME_PX
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::shell_chrome::MENU_BAR_HEIGHT_PX;

    #[test]
    fn profile_modal_fits_720p_workspace_height() {
        let workspace_h = 720.0 - MENU_BAR_HEIGHT_PX - 36.0 - 28.0;
        assert!(
            profile_modal_total_height_px() <= workspace_h - 24.0,
            "modal {} should fit in workspace {}",
            profile_modal_total_height_px(),
            workspace_h
        );
    }

}
