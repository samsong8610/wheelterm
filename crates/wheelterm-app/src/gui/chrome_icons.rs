//! Icon sets used by Activity Rail and Toolbar (single source for asset-load tests).

use gpui_kit::assets::IconName;

/// Every icon shown on the activity rail (3).
pub const ACTIVITY_RAIL_ICONS: &[IconName] =
    &[IconName::FolderTree, IconName::Network, IconName::HardDrive];

/// Every icon shown on the main toolbar (12).
pub const TOOLBAR_ICONS: &[IconName] = &[
    IconName::Plus,
    IconName::Terminal,
    IconName::Import,
    IconName::Columns2,
    IconName::Rows2,
    IconName::RefreshCcw,
    IconName::PanelLeft,
    IconName::Command,
    IconName::LockKeyhole,
    IconName::Activity,
    IconName::FileText,
    IconName::Package,
];

pub fn all_chrome_icon_paths() -> Vec<gpui_kit::SharedString> {
    let mut paths = Vec::with_capacity(ACTIVITY_RAIL_ICONS.len() + TOOLBAR_ICONS.len());
    for icon in ACTIVITY_RAIL_ICONS.iter().chain(TOOLBAR_ICONS.iter()) {
        paths.push(icon.path());
    }
    paths
}
