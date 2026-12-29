//! Built-in [`SessionMiddleware`] implementations (paste guard, OSC filter).

use async_trait::async_trait;

use wheelterm_terminal::ClipboardPolicy;

use crate::error::CoreResult;
use crate::profile::Profile;
use crate::session::SessionMiddleware;

/// Outcome when the user attempts to paste into a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteIntercept {
    /// Send these bytes to the peer (may include bracketed-paste wrappers).
    Send(Vec<u8>),
    /// UI must confirm before sending the original paste text.
    RequireConfirmation { text: String },
    /// Do not send (caller chose to block).
    Blocked,
}

/// Context for paste handling (terminal mode flags, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasteContext {
    pub bracketed_paste_enabled: bool,
}

/// Extension hook for paste; default middleware passes UTF-8 bytes through unchanged.
#[async_trait]
pub trait PasteMiddleware: Send + Sync {
    async fn on_paste(&self, text: &str, ctx: PasteContext) -> CoreResult<PasteIntercept>;
}

/// Detect multiline paste and optionally require confirmation; applies bracketed paste wrapping.
#[derive(Debug, Clone)]
pub struct MultilinePasteGuard {
    pub require_confirmation: bool,
}

impl Default for MultilinePasteGuard {
    fn default() -> Self {
        Self {
            require_confirmation: true,
        }
    }
}

impl MultilinePasteGuard {
    pub fn prepare_paste(text: &str, ctx: PasteContext) -> PasteIntercept {
        let wrapped = Self::wrap_if_bracketed(text, ctx.bracketed_paste_enabled);
        PasteIntercept::Send(wrapped)
    }

    pub fn is_multiline(text: &str) -> bool {
        text.contains('\n') || text.contains('\r')
    }

    pub fn wrap_if_bracketed(text: &str, bracketed: bool) -> Vec<u8> {
        if bracketed {
            let mut out = Vec::with_capacity(text.len() + 16);
            out.extend_from_slice(b"\x1b[200~");
            out.extend_from_slice(text.as_bytes());
            out.extend_from_slice(b"\x1b[201~");
            out
        } else {
            text.as_bytes().to_vec()
        }
    }
}

#[async_trait]
impl PasteMiddleware for MultilinePasteGuard {
    async fn on_paste(&self, text: &str, ctx: PasteContext) -> CoreResult<PasteIntercept> {
        if self.require_confirmation && Self::is_multiline(text) {
            return Ok(PasteIntercept::RequireConfirmation {
                text: text.to_string(),
            });
        }
        Ok(Self::prepare_paste(text, ctx))
    }
}

#[async_trait]
impl SessionMiddleware for MultilinePasteGuard {
    async fn on_session_start(&self, _profile: &Profile) -> CoreResult<()> {
        Ok(())
    }

    async fn on_bytes_from_peer(&self, _data: &mut Vec<u8>) -> CoreResult<()> {
        Ok(())
    }

    async fn on_bytes_to_peer(&self, _data: &mut Vec<u8>) -> CoreResult<()> {
        Ok(())
    }
}

/// Strip or neutralize OSC 52 **read** sequences when clipboard read is disallowed.
#[derive(Debug, Clone, Copy)]
pub struct OscFilterMiddleware {
    pub policy: ClipboardPolicy,
}

impl OscFilterMiddleware {
    pub fn filter_peer_bytes(data: &mut Vec<u8>, policy: ClipboardPolicy) {
        if policy.allow_osc52_read {
            return;
        }
        Self::strip_osc52_reads(data);
    }

    /// Remove OSC sequences of the form `ESC ] 52 ; … ; ? ST` (clipboard read).
    fn strip_osc52_reads(data: &mut Vec<u8>) {
        let mut i = 0;
        while i < data.len() {
            if data[i] != 0x1b {
                i += 1;
                continue;
            }
            if i + 1 >= data.len() {
                break;
            }
            if data[i + 1] != b']' {
                i += 1;
                continue;
            }
            let start = i;
            i += 2;
            let mut payload = Vec::new();
            let mut terminated = false;
            while i < data.len() {
                let b = data[i];
                if b == 0x07 || b == 0x1b {
                    terminated = true;
                    if b == 0x1b && i + 1 < data.len() && data[i + 1] == b'\\' {
                        i += 2;
                    } else {
                        i += 1;
                    }
                    break;
                }
                payload.push(b);
                i += 1;
            }
            if !terminated {
                break;
            }
            let payload_str = String::from_utf8_lossy(&payload);
            if payload_str.starts_with("52") && payload_str.contains(";?") {
                data.drain(start..i);
                i = start;
            }
        }
    }
}

#[async_trait]
impl SessionMiddleware for OscFilterMiddleware {
    async fn on_session_start(&self, _profile: &Profile) -> CoreResult<()> {
        Ok(())
    }

    async fn on_bytes_from_peer(&self, data: &mut Vec<u8>) -> CoreResult<()> {
        Self::filter_peer_bytes(data, self.policy);
        Ok(())
    }

    async fn on_bytes_to_peer(&self, _data: &mut Vec<u8>) -> CoreResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn multiline_paste_requires_confirmation() {
        let guard = MultilinePasteGuard::default();
        let result = guard
            .on_paste(
                "line1\nline2",
                PasteContext {
                    bracketed_paste_enabled: false,
                },
            )
            .await
            .unwrap();
        assert!(matches!(result, PasteIntercept::RequireConfirmation { .. }));
    }

    #[tokio::test]
    async fn single_line_passes_through() {
        let guard = MultilinePasteGuard {
            require_confirmation: true,
        };
        let result = guard
            .on_paste(
                "hello",
                PasteContext {
                    bracketed_paste_enabled: false,
                },
            )
            .await
            .unwrap();
        match result {
            PasteIntercept::Send(bytes) => assert_eq!(bytes, b"hello"),
            _ => panic!("expected send"),
        }
    }

    #[tokio::test]
    async fn bracketed_wrap_when_enabled() {
        let wrapped = MultilinePasteGuard::wrap_if_bracketed("x", true);
        assert_eq!(wrapped, b"\x1b[200~x\x1b[201~");
    }

    #[tokio::test]
    async fn confirmed_multiline_uses_bracketed() {
        let result = MultilinePasteGuard::prepare_paste(
            "a\nb",
            PasteContext {
                bracketed_paste_enabled: true,
            },
        );
        match result {
            PasteIntercept::Send(bytes) => {
                assert!(bytes.starts_with(b"\x1b[200~"));
                assert!(bytes.ends_with(b"\x1b[201~"));
            }
            _ => panic!("expected send"),
        }
    }

    #[test]
    fn osc52_read_stripped_when_disabled() {
        let mut data = b"before\x1b]52;c;?\x07after".to_vec();
        OscFilterMiddleware::filter_peer_bytes(
            &mut data,
            ClipboardPolicy {
                allow_osc52_read: false,
                allow_osc52_write: true,
                confirm_multiline_paste: true,
            },
        );
        assert_eq!(data, b"beforeafter");
    }

    #[test]
    fn osc52_read_allowed_when_policy_permits() {
        let mut data = b"\x1b]52;c;?\x07".to_vec();
        OscFilterMiddleware::filter_peer_bytes(
            &mut data,
            ClipboardPolicy {
                allow_osc52_read: true,
                allow_osc52_write: true,
                confirm_multiline_paste: true,
            },
        );
        assert_eq!(data.len(), 9);
    }
}
