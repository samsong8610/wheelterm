//! Terminal emulator abstraction — isolates `alacritty_terminal` behind traits.

mod alacritty_engine;
mod ansi;
mod memory_policy;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use alacritty_engine::AlacrittyTerminalEngine;
pub use ansi::strip_ansi_escapes;
pub use memory_policy::{estimate_snapshot_bytes, should_retain_snapshot, ScrollbackMemoryBudget};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalSize {
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellAttributes {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
    pub dim: bool,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellSnapshot {
    pub ch: char,
    pub fg: RgbColor,
    pub bg: RgbColor,
    pub attrs: CellAttributes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorShape {
    Block,
    Underline,
    Beam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorInfo {
    pub col: u16,
    pub row: u16,
    pub shape: CursorShape,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalSnapshot {
    pub cols: u16,
    pub rows: u16,
    pub cells: Vec<CellSnapshot>,
    pub cursor: CursorInfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageRegion {
    pub line_start: usize,
    pub line_end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TerminalEvent {
    Output {
        data: Vec<u8>,
    },
    TitleChanged {
        title: String,
    },
    Damage {
        regions: Vec<DamageRegion>,
    },
    Bell,
    ClipboardWrite {
        text: String,
    },
    ClipboardReadRequest,
    /// Responses to DA/DSR/OSC color queries, etc.
    PtyWrite {
        data: Vec<u8>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardPolicy {
    pub allow_osc52_read: bool,
    pub allow_osc52_write: bool,
    pub confirm_multiline_paste: bool,
}

impl Default for ClipboardPolicy {
    fn default() -> Self {
        Self {
            allow_osc52_read: false,
            allow_osc52_write: true,
            confirm_multiline_paste: true,
        }
    }
}

#[derive(Debug, Error)]
pub enum TerminalError {
    #[error("invalid size")]
    InvalidSize,
    #[error("engine error: {0}")]
    Engine(String),
}

pub type TerminalResult<T> = Result<T, TerminalError>;

/// Match coordinates in terminal grid space (0-based column; line is viewport-relative from top).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextMatch {
    pub line: usize,
    pub column: usize,
}

/// Scroll the visible region through scrollback history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollAction {
    Lines(i32),
    PageUp,
    PageDown,
}

pub const BRACKETED_PASTE_START: &[u8] = b"\x1b[200~";
pub const BRACKETED_PASTE_END: &[u8] = b"\x1b[201~";

/// Wrap paste payload with bracketed-paste ANSI sequences when the terminal requested it.
pub fn wrap_bracketed_paste(text: &[u8], bracketed_paste_enabled: bool) -> Vec<u8> {
    if !bracketed_paste_enabled {
        return text.to_vec();
    }
    let mut out =
        Vec::with_capacity(text.len() + BRACKETED_PASTE_START.len() + BRACKETED_PASTE_END.len());
    out.extend_from_slice(BRACKETED_PASTE_START);
    out.extend_from_slice(text);
    out.extend_from_slice(BRACKETED_PASTE_END);
    out
}

/// Backend-agnostic terminal engine (Alacritty, mocks, etc.).
pub trait TerminalEngine: Send {
    fn size(&self) -> TerminalSize;
    fn resize(&mut self, size: TerminalSize) -> TerminalResult<()>;
    fn write_bytes(&mut self, data: &[u8]) -> TerminalResult<Vec<TerminalEvent>>;
    fn reset_damage(&mut self);
    fn clipboard_policy(&self) -> ClipboardPolicy;
    fn snapshot(&self) -> TerminalSnapshot;
}

/// No-op engine for unit tests and headless CI.
#[derive(Debug)]
pub struct NullTerminalEngine {
    size: TerminalSize,
    policy: ClipboardPolicy,
}

impl Default for NullTerminalEngine {
    fn default() -> Self {
        Self::new(80, 24)
    }
}

impl NullTerminalEngine {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            size: TerminalSize { cols, rows },
            policy: ClipboardPolicy::default(),
        }
    }
}

impl TerminalEngine for NullTerminalEngine {
    fn size(&self) -> TerminalSize {
        self.size
    }

    fn resize(&mut self, size: TerminalSize) -> TerminalResult<()> {
        if size.cols == 0 || size.rows == 0 {
            return Err(TerminalError::InvalidSize);
        }
        self.size = size;
        Ok(())
    }

    fn write_bytes(&mut self, data: &[u8]) -> TerminalResult<Vec<TerminalEvent>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![TerminalEvent::Output {
            data: data.to_vec(),
        }])
    }

    fn reset_damage(&mut self) {}

    fn clipboard_policy(&self) -> ClipboardPolicy {
        self.policy
    }

    fn snapshot(&self) -> TerminalSnapshot {
        let count = self.size.cols as usize * self.size.rows as usize;
        TerminalSnapshot {
            cols: self.size.cols,
            rows: self.size.rows,
            cells: vec![
                CellSnapshot {
                    ch: ' ',
                    fg: RgbColor::new(0xcc, 0xcc, 0xcc),
                    bg: RgbColor::new(0x1e, 0x1e, 0x1e),
                    attrs: CellAttributes::default(),
                };
                count
            ],
            cursor: CursorInfo {
                col: 0,
                row: 0,
                shape: CursorShape::Block,
                visible: true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_engine_resize_and_output() {
        let mut engine = NullTerminalEngine::new(80, 24);
        assert_eq!(engine.size().cols, 80);
        engine
            .resize(TerminalSize {
                cols: 120,
                rows: 40,
            })
            .unwrap();
        let events = engine
            .write_bytes(b"hello")
            .expect("write_bytes should succeed");
        assert_eq!(events.len(), 1);
        match &events[0] {
            TerminalEvent::Output { data } => assert_eq!(data, b"hello"),
            _ => panic!("expected output event"),
        }
    }

    #[test]
    fn clipboard_policy_defaults_secure() {
        let policy = ClipboardPolicy::default();
        assert!(!policy.allow_osc52_read);
        assert!(policy.confirm_multiline_paste);
    }

    #[test]
    fn terminal_event_serde() {
        let ev = TerminalEvent::TitleChanged {
            title: "vim".into(),
        };
        let json = serde_json::to_string(&ev).expect("serialize event");
        let back: TerminalEvent = serde_json::from_str(&json).expect("deserialize event");
        assert_eq!(ev, back);
    }

    #[test]
    fn alacritty_engine_ansi_and_damage() {
        let mut engine = AlacrittyTerminalEngine::new(80, 24);
        let events = engine
            .write_bytes(b"hello world\r\n")
            .expect("write should work");
        assert!(events
            .iter()
            .any(|e| matches!(e, TerminalEvent::Damage { .. })));
        let snap = engine.snapshot();
        assert_eq!(snap.cols, 80);
        assert_eq!(snap.rows, 24);
        assert_eq!(snap.cells[0].ch, 'h');
    }

    #[test]
    fn alacritty_scrollback_and_display_offset() {
        let mut engine = AlacrittyTerminalEngine::with_scrollback(40, 5, 20);
        assert_eq!(engine.scrollback_limit(), 20);
        let mut buf = Vec::new();
        for i in 0..10 {
            buf.extend_from_slice(format!("row-{i}\r\n").as_bytes());
        }
        engine.write_bytes(&buf).unwrap();
        assert!(engine.history_line_count() >= 4);
        assert_eq!(engine.scrollback_lines().len(), engine.history_line_count());
        engine.scroll_display(ScrollAction::Lines(2));
        assert_eq!(engine.display_offset(), 2);
        assert!(engine.viewport_line(0).unwrap().starts_with("row-"));
    }

    #[test]
    fn alacritty_search_literal_and_regex() {
        let mut engine = AlacrittyTerminalEngine::new(40, 5);
        engine.write_bytes(b"find foo and food\r\nbar\r\n").unwrap();
        let literal = engine.search_literal("foo");
        assert!(!literal.is_empty());
        assert!(literal.iter().any(|m| m.column == 5));
        let regex = engine.search_regex(r"foo\w*").unwrap();
        assert!(!regex.is_empty());
    }

    #[test]
    fn alacritty_selection_text() {
        let mut engine = AlacrittyTerminalEngine::new(20, 3);
        engine.write_bytes(b"hello world\r\n").unwrap();
        engine.set_selection_simple(0, 0, 0, 4);
        assert_eq!(engine.selection_text().as_deref(), Some("hello"));
    }

    #[test]
    fn alacritty_bracketed_paste_mode_and_wrap() {
        let mut engine = AlacrittyTerminalEngine::new(20, 3);
        assert!(!engine.bracketed_paste_enabled());
        engine.write_bytes(b"\x1b[?2004h").unwrap();
        assert!(engine.bracketed_paste_enabled());
        let wrapped = wrap_bracketed_paste(b"paste", true);
        assert_eq!(wrapped, b"\x1b[200~paste\x1b[201~");
    }

    #[test]
    fn alacritty_title_and_bell_events() {
        let mut engine = AlacrittyTerminalEngine::new(20, 3);
        let events = engine.write_bytes(b"\x1b]0;vim\x07\x07").unwrap();
        assert!(events.iter().any(|e| matches!(e, TerminalEvent::Bell)));
        assert!(events
            .iter()
            .any(|e| matches!(e, TerminalEvent::TitleChanged { title } if title == "vim")));
    }

    #[test]
    fn alacritty_enforce_scrollback_cap() {
        let mut engine = AlacrittyTerminalEngine::with_scrollback(40, 5, 20);
        let mut buf = Vec::new();
        for i in 0..30 {
            buf.extend_from_slice(format!("row-{i}\r\n").as_bytes());
        }
        engine.write_bytes(&buf).unwrap();
        assert!(engine.history_line_count() > 5);
        engine.enforce_scrollback_cap(5);
        assert!(engine.history_line_count() <= 5);
    }

    #[test]
    fn alacritty_high_throughput_stress() {
        let mut engine = AlacrittyTerminalEngine::new(120, 40);
        let chunk = b"y\n".repeat(8192);
        let events = engine.write_bytes(&chunk).expect("stress write");
        assert!(!events.is_empty());
        engine.reset_damage();
        let snap = engine.snapshot();
        assert!(snap.cells.iter().any(|c| c.ch == 'y'));
    }
}
