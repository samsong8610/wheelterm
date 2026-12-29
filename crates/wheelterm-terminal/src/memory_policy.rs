//! Scrollback and grid snapshot memory budgets (Phase 3 productization).

use crate::{CellSnapshot, TerminalSnapshot};

/// Defaults inspired by Tabby-style ~8 MiB visible grid budget (see PRD).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollbackMemoryBudget {
    /// Max scrollback lines while the tab is focused / on-screen.
    pub active_scrollback_lines: usize,
    /// Stricter cap once a tab goes off-screen (history may be cleared to satisfy).
    pub inactive_scrollback_lines: usize,
    /// Upper bound for retaining a full-grid render snapshot (bytes, estimated).
    pub max_grid_snapshot_bytes: usize,
}

impl Default for ScrollbackMemoryBudget {
    fn default() -> Self {
        Self {
            active_scrollback_lines: 5_000,
            inactive_scrollback_lines: 500,
            max_grid_snapshot_bytes: 8 * 1024 * 1024,
        }
    }
}

impl ScrollbackMemoryBudget {
    pub fn scrollback_limit_for(&self, tab_visible: bool) -> usize {
        if tab_visible {
            self.active_scrollback_lines
        } else {
            self.inactive_scrollback_lines
        }
    }
}

/// Rough byte estimate for a terminal grid snapshot (for cache eviction).
pub fn estimate_snapshot_bytes(snapshot: &TerminalSnapshot) -> usize {
    snapshot
        .cells
        .len()
        .saturating_mul(std::mem::size_of::<CellSnapshot>())
}

/// Whether a cached grid snapshot should be dropped under the byte budget.
pub fn should_retain_snapshot(
    snapshot: &TerminalSnapshot,
    budget: &ScrollbackMemoryBudget,
) -> bool {
    estimate_snapshot_bytes(snapshot) <= budget.max_grid_snapshot_bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellAttributes, CursorInfo, CursorShape, RgbColor};

    fn sample_snapshot(cells: usize) -> TerminalSnapshot {
        TerminalSnapshot {
            cols: 80,
            rows: (cells / 80).max(1) as u16,
            cells: vec![
                CellSnapshot {
                    ch: ' ',
                    fg: RgbColor::new(0, 0, 0),
                    bg: RgbColor::new(0, 0, 0),
                    attrs: CellAttributes::default(),
                };
                cells
            ],
            cursor: CursorInfo {
                col: 0,
                row: 0,
                shape: CursorShape::Block,
                visible: true,
            },
        }
    }

    #[test]
    fn budget_limits_differ_for_active_tab() {
        let b = ScrollbackMemoryBudget::default();
        assert!(b.active_scrollback_lines > b.inactive_scrollback_lines);
        assert_eq!(b.scrollback_limit_for(true), b.active_scrollback_lines);
        assert_eq!(b.scrollback_limit_for(false), b.inactive_scrollback_lines);
    }

    #[test]
    fn snapshot_budget_rejects_oversized_grid() {
        let budget = ScrollbackMemoryBudget {
            max_grid_snapshot_bytes: 1024,
            ..Default::default()
        };
        let huge = sample_snapshot(10_000);
        assert!(!should_retain_snapshot(&huge, &budget));
        let small = sample_snapshot(10);
        assert!(should_retain_snapshot(&small, &budget));
    }

    #[test]
    fn stress_estimate_many_cells() {
        let budget = ScrollbackMemoryBudget::default();
        let cells = budget.max_grid_snapshot_bytes / std::mem::size_of::<CellSnapshot>() + 1024;
        let snap = sample_snapshot(cells);
        let bytes = estimate_snapshot_bytes(&snap);
        assert!(bytes > budget.max_grid_snapshot_bytes);
        assert!(!should_retain_snapshot(&snap, &budget));
    }
}
