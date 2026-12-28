//! Terminal emulator abstraction — isolates `alacritty_terminal` (Phase 1+) behind traits.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalSize {
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageRegion {
    pub line_start: usize,
    pub line_end: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TerminalEvent {
    Output { data: Vec<u8> },
    TitleChanged { title: String },
    Damage { regions: Vec<DamageRegion> },
    Bell,
    ClipboardWrite { text: String },
    ClipboardReadRequest,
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
}
