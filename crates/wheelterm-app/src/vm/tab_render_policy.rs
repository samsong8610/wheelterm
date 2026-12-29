//! Coordinates per-tab render cadence and off-screen snapshot eviction.

use wheelterm_terminal::ScrollbackMemoryBudget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabRenderMode {
    /// Focused / visible tab — full frame rate and active scrollback budget.
    Active,
    /// Background tab — drop redundant grid snapshots and tighten scrollback.
    Offscreen,
}

#[derive(Debug, Default)]
pub struct TabRenderCoordinator {
    pub active_slot: Option<usize>,
    pub budget: ScrollbackMemoryBudget,
}

impl TabRenderCoordinator {
    pub fn with_budget(budget: ScrollbackMemoryBudget) -> Self {
        Self {
            active_slot: None,
            budget,
        }
    }

    pub fn set_active_slot(&mut self, slot: Option<usize>) {
        self.active_slot = slot;
    }

    pub fn mode_for_slot(&self, slot: usize) -> TabRenderMode {
        if self.active_slot == Some(slot) {
            TabRenderMode::Active
        } else {
            TabRenderMode::Offscreen
        }
    }

    pub fn scrollback_cap_for_slot(&self, slot: usize) -> usize {
        let visible = self.active_slot == Some(slot);
        self.budget.scrollback_limit_for(visible)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_active_slot_gets_full_mode() {
        let mut coord = TabRenderCoordinator::default();
        coord.set_active_slot(Some(2));
        assert_eq!(coord.mode_for_slot(2), TabRenderMode::Active);
        assert_eq!(coord.mode_for_slot(1), TabRenderMode::Offscreen);
        assert!(coord.scrollback_cap_for_slot(2) > coord.scrollback_cap_for_slot(1));
    }
}
