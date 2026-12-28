//! Local / Remote / Dynamic SOCKS5 tunnel management (russh + fast-socks5).

use wheelterm_core::{CoreResult, TunnelRule};

#[derive(Debug, Default)]
pub struct TunnelManager {
    active: Vec<TunnelRule>,
}

impl TunnelManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn plan(&mut self, rules: &[TunnelRule]) -> CoreResult<()> {
        self.active = rules.to_vec();
        Ok(())
    }

    pub fn active_rules(&self) -> &[TunnelRule] {
        &self.active
    }
}
