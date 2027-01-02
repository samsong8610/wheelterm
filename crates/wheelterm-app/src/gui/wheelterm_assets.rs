//! WheelTerm asset source: default gpui-kit component bundle first, full Lucide catalog as fallback.

use std::borrow::Cow;

use gpui_kit::assets::{AllAssets, Assets};
use gpui_kit::{AssetSource, Result, SharedString};

/// Register with `Application::with_assets(WheeltermAssets)` so chrome icons resolve to real SVG bytes.
#[derive(Clone, Copy, Debug, Default)]
pub struct WheeltermAssets;

impl WheeltermAssets {
    /// The [`AssetSource`] used at runtime (for icon-load regression tests).
    pub fn for_app() -> Self {
        Self
    }
}

impl AssetSource for WheeltermAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let default = Assets;
        match default.load(path) {
            Ok(Some(bytes)) => Ok(Some(bytes)),
            Ok(None) | Err(_) => AllAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        AllAssets.list(path)
    }
}

#[cfg(all(test, feature = "gui"))]
mod tests {
    use super::*;
    use crate::gui::chrome_icons::all_chrome_icon_paths;

    #[test]
    fn every_chrome_icon_path_loads_non_empty_svg() {
        let assets = WheeltermAssets::for_app();
        for path in all_chrome_icon_paths() {
            let path_str = path.as_ref();
            let loaded = assets
                .load(path_str)
                .unwrap_or_else(|e| panic!("load failed for {path_str}: {e}"));
            let bytes = loaded.unwrap_or_else(|| panic!("missing asset at {path_str}"));
            assert!(!bytes.is_empty(), "empty bytes for {path_str}");
            assert!(
                matches!(bytes, Cow::Borrowed(_)),
                "icon {path_str} must be statically embedded (rust-embed debug-embed)"
            );
            let text = std::str::from_utf8(&bytes).unwrap_or_else(|_| {
                panic!("icon {path_str} is not utf-8 svg");
            });
            assert!(
                text.contains("<svg"),
                "icon {path_str} does not look like svg: {}",
                &text[..text.len().min(80)]
            );
        }
    }
}
