//! Terminal emulator abstraction — isolates `alacritty_terminal` behind traits.

mod alacritty_engine;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use alacritty_engine::AlacrittyTerminalEngine;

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
