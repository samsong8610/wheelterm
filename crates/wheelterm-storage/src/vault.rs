//! Master-password vault (Argon2id + XChaCha20Poly1305) for portable secrets.

use serde::{Deserialize, Serialize};

use wheelterm_core::CoreResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultConfig {
    pub enabled: bool,
    pub kdf_memory_kib: u32,
    pub kdf_iterations: u32,
}

impl Default for VaultConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            kdf_memory_kib: 19_456,
            kdf_iterations: 3,
        }
    }
}

#[derive(Debug, Default)]
pub struct EncryptedVault {
    config: VaultConfig,
}

impl EncryptedVault {
    pub fn new(config: VaultConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &VaultConfig {
        &self.config
    }

    pub fn unlock_placeholder(&self, _passphrase: &str) -> CoreResult<()> {
        Ok(())
    }
}
