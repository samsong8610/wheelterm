//! Scrollback, search, and selection state (terminal engine agnostic).

use wheelterm_terminal::{ScrollAction, TextMatch};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchMode {
    #[default]
    Literal,
    Regex,
}

#[derive(Debug, Default)]
pub struct TerminalInteractionState {
    pub search_open: bool,
    pub search_query: String,
    pub search_mode: SearchMode,
    pub case_sensitive: bool,
    pub match_index: usize,
    pub matches: Vec<TextMatch>,
    pub search_error: Option<String>,
    pub display_scroll_lines: i32,
}

impl TerminalInteractionState {
    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_query.clear();
        self.matches.clear();
        self.match_index = 0;
        self.search_error = None;
    }

    pub fn open_search(&mut self) {
        self.search_open = true;
    }

    pub fn toggle_search(&mut self) {
        if self.search_open {
            self.close_search();
        } else {
            self.open_search();
        }
    }

    pub fn toggle_case_sensitive(&mut self) {
        self.case_sensitive = !self.case_sensitive;
        self.match_index = 0;
    }

    pub fn set_query(&mut self, query: String) {
        self.search_query = query;
        self.match_index = 0;
    }

    pub fn apply_scroll_action(&mut self, action: ScrollAction) {
        match action {
            ScrollAction::Lines(n) => self.display_scroll_lines += n,
            ScrollAction::PageUp => self.display_scroll_lines += 10,
            ScrollAction::PageDown => {
                self.display_scroll_lines = self.display_scroll_lines.saturating_sub(10)
            }
        }
    }

    pub fn sync_matches(&mut self, matches: Vec<TextMatch>, error: Option<String>) {
        self.search_error = error;
        self.matches = matches;
        if self.match_index >= self.matches.len() {
            self.match_index = 0;
        }
    }

    pub fn next_match(&mut self) -> Option<TextMatch> {
        if self.matches.is_empty() {
            return None;
        }
        self.match_index = (self.match_index + 1) % self.matches.len();
        Some(self.matches[self.match_index])
    }

    /// Previous match; when invoked with `wrap_forward`, behaves like Shift+Enter (backward step).
    pub fn prev_match(&mut self) -> Option<TextMatch> {
        if self.matches.is_empty() {
            return None;
        }
        if self.match_index == 0 {
            self.match_index = self.matches.len() - 1;
        } else {
            self.match_index -= 1;
        }
        Some(self.matches[self.match_index])
    }

    pub fn match_label(&self) -> String {
        if self.matches.is_empty() {
            return "0/0".into();
        }
        format!("{}/{}", self.match_index + 1, self.matches.len())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SelectionRange {
    pub start_row: u16,
    pub start_col: u16,
    pub end_row: u16,
    pub end_col: u16,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_navigation_wraps() {
        let mut state = TerminalInteractionState::default();
        state.sync_matches(
            vec![
                TextMatch { line: 0, column: 0 },
                TextMatch { line: 1, column: 2 },
            ],
            None,
        );
        assert_eq!(state.next_match().unwrap().line, 1);
        assert_eq!(state.next_match().unwrap().line, 0);
        assert_eq!(state.prev_match().unwrap().line, 1);
    }

    #[test]
    fn scroll_accumulates() {
        let mut state = TerminalInteractionState::default();
        state.apply_scroll_action(ScrollAction::Lines(3));
        state.apply_scroll_action(ScrollAction::PageUp);
        assert_eq!(state.display_scroll_lines, 13);
    }

    #[test]
    fn toggle_search_clears() {
        let mut state = TerminalInteractionState {
            search_open: true,
            search_query: "x".into(),
            ..Default::default()
        };
        state.toggle_search();
        assert!(!state.search_open);
        assert!(state.search_query.is_empty());
    }

    #[test]
    fn esc_closes_via_close_search() {
        let mut state = TerminalInteractionState {
            search_open: true,
            search_query: "find".into(),
            ..Default::default()
        };
        state.close_search();
        assert!(!state.search_open);
        assert!(state.search_query.is_empty());
    }

    #[test]
    fn case_toggle_resets_index() {
        let mut state = TerminalInteractionState {
            match_index: 2,
            ..Default::default()
        };
        state.toggle_case_sensitive();
        assert!(state.case_sensitive);
        assert_eq!(state.match_index, 0);
    }
}
