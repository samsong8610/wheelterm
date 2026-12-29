//! Multiline paste confirmation flow (pairs with [`MultilinePasteGuard`]).

use wheelterm_core::{MultilinePasteGuard, PasteContext, PasteIntercept};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PasteConfirmView {
    #[default]
    Hidden,
    Pending {
        line_count: usize,
        preview_lines: Vec<String>,
        full_text: String,
    },
}

#[derive(Debug, Default)]
pub struct PasteConfirmController {
    pub view: PasteConfirmView,
    bracketed_paste_enabled: bool,
}

impl PasteConfirmController {
    pub fn set_bracketed_paste(&mut self, enabled: bool) {
        self.bracketed_paste_enabled = enabled;
    }

    pub fn offer_paste(&mut self, text: &str, guard: &MultilinePasteGuard) -> PasteIntercept {
        let ctx = PasteContext {
            bracketed_paste_enabled: self.bracketed_paste_enabled,
        };
        if guard.require_confirmation && (text.contains('\n') || text.contains('\r')) {
            let lines: Vec<&str> = text.split(['\n', '\r']).filter(|l| !l.is_empty()).collect();
            let line_count = text.lines().count().max(1);
            let preview_lines: Vec<String> =
                lines.iter().take(8).map(|s| (*s).to_string()).collect();
            self.view = PasteConfirmView::Pending {
                line_count,
                preview_lines,
                full_text: text.to_string(),
            };
            return PasteIntercept::RequireConfirmation {
                text: text.to_string(),
            };
        }
        MultilinePasteGuard::prepare_paste(text, ctx)
    }

    pub fn confirm(&mut self) -> Option<Vec<u8>> {
        match std::mem::replace(&mut self.view, PasteConfirmView::Hidden) {
            PasteConfirmView::Pending { full_text, .. } => {
                let bytes = MultilinePasteGuard::prepare_paste(
                    &full_text,
                    PasteContext {
                        bracketed_paste_enabled: self.bracketed_paste_enabled,
                    },
                );
                match bytes {
                    PasteIntercept::Send(b) => Some(b),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub fn cancel(&mut self) {
        self.view = PasteConfirmView::Hidden;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_shows_modal() {
        let mut ctrl = PasteConfirmController::default();
        let guard = MultilinePasteGuard::default();
        let result = ctrl.offer_paste("a\nb\nc", &guard);
        assert!(matches!(result, PasteIntercept::RequireConfirmation { .. }));
        assert!(
            matches!(ctrl.view, PasteConfirmView::Pending { line_count, .. } if line_count >= 2)
        );
    }

    #[test]
    fn single_line_no_modal() {
        let mut ctrl = PasteConfirmController::default();
        let guard = MultilinePasteGuard::default();
        let result = ctrl.offer_paste("hello", &guard);
        assert!(matches!(result, PasteIntercept::Send(_)));
        assert_eq!(ctrl.view, PasteConfirmView::Hidden);
    }

    #[test]
    fn confirm_sends_bracketed_when_enabled() {
        let mut ctrl = PasteConfirmController::default();
        ctrl.set_bracketed_paste(true);
        let guard = MultilinePasteGuard::default();
        ctrl.offer_paste("x\ny", &guard);
        let bytes = ctrl.confirm().expect("confirmed");
        assert!(bytes.starts_with(b"\x1b[200~"));
    }

    #[test]
    fn cancel_clears_pending() {
        let mut ctrl = PasteConfirmController::default();
        let guard = MultilinePasteGuard::default();
        ctrl.offer_paste("a\nb", &guard);
        ctrl.cancel();
        assert_eq!(ctrl.view, PasteConfirmView::Hidden);
        assert!(ctrl.confirm().is_none());
    }
}
