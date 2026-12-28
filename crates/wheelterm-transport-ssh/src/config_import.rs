//! OpenSSH config import via `ssh2-config` (Phase 1).

use wheelterm_core::CoreResult;

#[derive(Debug, Default)]
pub struct SshConfigImporter;

impl SshConfigImporter {
    pub fn new() -> Self {
        Self
    }

    /// Placeholder: parse `~/.ssh/config` paths in Phase 1.
    pub fn load_placeholder(&self) -> CoreResult<()> {
        Ok(())
    }
}
