//! Shared toolbar / activity-rail tooltip labels from the keymap registry.

use gpui_kit::SharedString;

use crate::vm::{KeymapAction, KeymapRegistry};

pub fn chrome_tooltip_label(
    keymap: &KeymapRegistry,
    name: &str,
    shortcut: Option<KeymapAction>,
) -> SharedString {
    let label = match shortcut {
        Some(action) => {
            let chord = keymap.tooltip_label(action, cfg!(target_os = "macos"));
            if chord.is_empty() {
                name.to_string()
            } else {
                format!("{name} ({chord})")
            }
        }
        None => name.to_string(),
    };
    SharedString::from(label)
}
