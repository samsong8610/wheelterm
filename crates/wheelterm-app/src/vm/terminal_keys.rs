//! Terminal keystroke → PTY byte encoding (headless, unit-tested).

use super::keymap_registry::{GpuiModifiers, KeymapRegistry};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalKeystroke<'a> {
    pub key: &'a str,
    pub modifiers: GpuiModifiers,
    pub key_char: Option<&'a str>,
}

/// Map a GPUI-style keystroke to bytes for the PTY, or `None` when the app should handle it.
pub fn encode_terminal_keystroke(
    keystroke: &TerminalKeystroke<'_>,
    keymap: &KeymapRegistry,
) -> Option<Vec<u8>> {
    if keymap
        .resolve_global(keystroke.key, &keystroke.modifiers)
        .is_some()
    {
        return None;
    }
    if keymap.should_intercept_in_terminal(keystroke.key, &keystroke.modifiers) {
        return None;
    }

    let key = keystroke.key.to_ascii_lowercase();

    if keystroke.modifiers.control
        && !keystroke.modifiers.alt
        && !keystroke.modifiers.platform
        && key.len() == 1
    {
        if let Some(c) = key.chars().next() {
            if c.is_ascii_alphabetic() {
                let code = c.to_ascii_uppercase() as u8;
                return Some(vec![code - b'A' + 1]);
            }
        }
    }

    match key.as_str() {
        "enter" => Some(vec![b'\r']),
        "backspace" => Some(vec![0x7f]),
        "tab" => Some(vec![b'\t']),
        "escape" => Some(vec![0x1b]),
        "up" | "arrowup" => Some(b"\x1b[A".to_vec()),
        "down" | "arrowdown" => Some(b"\x1b[B".to_vec()),
        "right" | "arrowright" => Some(b"\x1b[C".to_vec()),
        "left" | "arrowleft" => Some(b"\x1b[D".to_vec()),
        "home" => Some(b"\x1b[H".to_vec()),
        "end" => Some(b"\x1b[F".to_vec()),
        "delete" => Some(b"\x1b[3~".to_vec()),
        "pageup" => Some(b"\x1b[5~".to_vec()),
        "pagedown" => Some(b"\x1b[6~".to_vec()),
        _ => keystroke
            .key_char
            .filter(|ch| !ch.is_empty())
            .map(|ch| ch.as_bytes().to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{pty_rule_key, KeymapAction, PtyKeyDisposition};

    fn mods(ctrl: bool, shift: bool) -> GpuiModifiers {
        GpuiModifiers {
            control: ctrl,
            alt: false,
            shift,
            platform: false,
        }
    }

    fn ks<'a>(
        key: &'a str,
        modifiers: GpuiModifiers,
        key_char: Option<&'a str>,
    ) -> TerminalKeystroke<'a> {
        TerminalKeystroke {
            key,
            modifiers,
            key_char,
        }
    }

    #[test]
    fn special_keys_match_common_terminal_expectations() {
        let km = KeymapRegistry::default();
        assert_eq!(
            encode_terminal_keystroke(&ks("enter", mods(false, false), None), &km),
            Some(vec![b'\r'])
        );
        assert_eq!(
            encode_terminal_keystroke(&ks("backspace", mods(false, false), None), &km),
            Some(vec![0x7f])
        );
        assert_eq!(
            encode_terminal_keystroke(&ks("tab", mods(false, false), None), &km),
            Some(vec![b'\t'])
        );
        assert_eq!(
            encode_terminal_keystroke(&ks("up", mods(false, false), None), &km),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            encode_terminal_keystroke(&ks("delete", mods(false, false), None), &km),
            Some(b"\x1b[3~".to_vec())
        );
    }

    #[test]
    fn ctrl_letters_map_to_c0_controls() {
        let km = KeymapRegistry::default();
        for (letter, byte) in [('a', 1u8), ('c', 3), ('d', 4), ('l', 12), ('z', 26)] {
            let key = letter.to_string();
            let encoded = encode_terminal_keystroke(&ks(&key, mods(true, false), None), &km)
                .expect("ctrl letter");
            assert_eq!(encoded, vec![byte]);
        }
    }

    #[test]
    fn intercepted_keys_do_not_encode() {
        let mut km = KeymapRegistry::default();
        assert!(
            encode_terminal_keystroke(&ks("f", mods(true, false), None), &km).is_none(),
            "Ctrl+F is app find"
        );
        assert!(
            encode_terminal_keystroke(&ks("p", mods(true, true), None), &km).is_none(),
            "Ctrl+Shift+P opens palette"
        );
        km.pty_rules.insert(
            pty_rule_key("r", &mods(true, false)),
            PtyKeyDisposition::InterceptApp,
        );
        assert!(encode_terminal_keystroke(&ks("r", mods(true, false), None), &km).is_none());
    }

    #[test]
    fn printable_key_char_forwarded() {
        let km = KeymapRegistry::default();
        assert_eq!(
            encode_terminal_keystroke(&ks("x", mods(false, false), Some("x")), &km),
            Some(b"x".to_vec())
        );
    }

    #[test]
    fn global_new_session_shortcuts_blocked() {
        let km = KeymapRegistry::default();
        if let Some(chord) = km.primary_binding(KeymapAction::NewLocalShell) {
            let key = chord.key.as_str();
            let m = GpuiModifiers {
                control: chord.ctrl,
                alt: chord.alt,
                shift: chord.shift,
                platform: chord.platform,
            };
            assert!(
                encode_terminal_keystroke(&ks(key, m, None), &km).is_none(),
                "new local shell chord should not go to pty"
            );
        }
    }
}
