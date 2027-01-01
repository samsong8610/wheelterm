//! Route profile secrets to encrypted vault or system keyring.

use std::sync::Arc;

use async_trait::async_trait;

use crate::{EncryptedVaultSecretStore, KeyringSecretStore, SecretStore};

#[derive(Clone)]
pub struct ComboSecretStore {
    keyring: KeyringSecretStore,
    vault: Option<Arc<EncryptedVaultSecretStore>>,
    /// When true, read/write secrets through the local vault (must be unlocked).
    use_vault: bool,
}

impl ComboSecretStore {
    pub fn new(
        keyring: KeyringSecretStore,
        vault: Option<Arc<EncryptedVaultSecretStore>>,
        use_vault: bool,
    ) -> Self {
        let has_vault = vault.is_some();
        Self {
            keyring,
            vault,
            use_vault: use_vault && has_vault,
        }
    }

    pub fn uses_vault(&self) -> bool {
        self.use_vault
    }
}

#[async_trait]
impl SecretStore for ComboSecretStore {
    async fn set_secret(&self, key: &str, value: &[u8]) -> wheelterm_core::CoreResult<()> {
        if self.use_vault {
            let vault = self
                .vault
                .as_ref()
                .ok_or_else(|| wheelterm_core::CoreError::VaultLocked)?;
            return vault.set_secret(key, value).await;
        }
        self.keyring.set_secret(key, value).await
    }

    async fn get_secret(&self, key: &str) -> wheelterm_core::CoreResult<Option<Vec<u8>>> {
        if self.use_vault {
            let vault = self
                .vault
                .as_ref()
                .ok_or_else(|| wheelterm_core::CoreError::VaultLocked)?;
            if let Some(bytes) = vault.get_secret(key).await? {
                return Ok(Some(bytes));
            }
        }
        self.keyring.get_secret(key).await
    }

    async fn delete_secret(&self, key: &str) -> wheelterm_core::CoreResult<()> {
        if self.use_vault {
            if let Some(vault) = &self.vault {
                let _ = vault.delete_secret(key).await;
            }
        }
        let _ = self.keyring.delete_secret(key).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    use crate::VaultConfig;

    #[tokio::test]
    async fn keyring_only_round_trip() {
        let combo =
            ComboSecretStore::new(KeyringSecretStore::new("wheelterm-test-combo"), None, false);
        let Ok(()) = combo.set_secret("profile:test:password", b"secret").await else {
            // Headless CI may lack a keyring backend.
            return;
        };
        let Some(got) = combo
            .get_secret("profile:test:password")
            .await
            .expect("get")
        else {
            return;
        };
        assert_eq!(got, b"secret");
        combo.delete_secret("profile:test:password").await.unwrap();
    }

    #[tokio::test]
    async fn vault_locked_returns_error_on_get() {
        let dir = TempDir::new().unwrap();
        let vault = Arc::new(EncryptedVaultSecretStore::new(
            dir.path().join("vault.bin"),
            VaultConfig::default(),
        ));
        let combo = ComboSecretStore::new(
            KeyringSecretStore::new("wheelterm-test-combo-2"),
            Some(vault),
            true,
        );
        let err = combo
            .get_secret("profile:x:password")
            .await
            .expect_err("locked");
        assert!(matches!(err, wheelterm_core::CoreError::VaultLocked));
    }
}
