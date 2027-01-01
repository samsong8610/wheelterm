//! Profile and secret persistence (rusqlite + keyring + encrypted vault).

mod combo_secret_store;
mod keyring_store;
mod quick_commands;
mod sqlite;
mod vault;

use async_trait::async_trait;

use wheelterm_core::{CoreResult, Profile, ProfileGroup, ProfileId};

pub use combo_secret_store::ComboSecretStore;
pub use keyring_store::KeyringSecretStore;
pub use quick_commands::{QuickCommand, QuickCommandGroup};
pub use sqlite::{sanitize_transport_for_storage, SqliteProfileStore};
pub use vault::{EncryptedVault, EncryptedVaultSecretStore, VaultConfig};

#[async_trait]
pub trait ProfileStore: Send + Sync {
    async fn load_profiles(&self) -> CoreResult<Vec<Profile>>;
    async fn save_profile(&self, profile: &Profile) -> CoreResult<()>;
    async fn delete_profile(&self, id: ProfileId) -> CoreResult<()>;
    async fn load_groups(&self) -> CoreResult<Vec<ProfileGroup>>;
    async fn save_group(&self, group: &ProfileGroup) -> CoreResult<()>;
}

#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn set_secret(&self, key: &str, value: &[u8]) -> CoreResult<()>;
    async fn get_secret(&self, key: &str) -> CoreResult<Option<Vec<u8>>>;
    async fn delete_secret(&self, key: &str) -> CoreResult<()>;
}

#[derive(Debug, Default)]
pub struct InMemoryStores {
    pub profiles: Vec<Profile>,
    pub groups: Vec<ProfileGroup>,
    _secrets: std::collections::HashMap<String, Vec<u8>>,
}

#[async_trait]
impl ProfileStore for InMemoryStores {
    async fn load_profiles(&self) -> CoreResult<Vec<Profile>> {
        Ok(self.profiles.clone())
    }

    async fn save_profile(&self, _profile: &Profile) -> CoreResult<()> {
        Err(wheelterm_core::CoreError::NotSupported(
            "in-memory save not implemented in stub".into(),
        ))
    }

    async fn delete_profile(&self, _id: ProfileId) -> CoreResult<()> {
        Ok(())
    }

    async fn load_groups(&self) -> CoreResult<Vec<ProfileGroup>> {
        Ok(self.groups.clone())
    }

    async fn save_group(&self, _group: &ProfileGroup) -> CoreResult<()> {
        Ok(())
    }
}

#[async_trait]
impl SecretStore for InMemoryStores {
    async fn set_secret(&self, _key: &str, _value: &[u8]) -> CoreResult<()> {
        Err(wheelterm_core::CoreError::NotSupported(
            "in-memory secret store is read-only stub".into(),
        ))
    }

    async fn get_secret(&self, _key: &str) -> CoreResult<Option<Vec<u8>>> {
        Ok(None)
    }

    async fn delete_secret(&self, _key: &str) -> CoreResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn in_memory_load_empty_profiles() {
        let store = InMemoryStores::default();
        let profiles = store.load_profiles().await.unwrap();
        assert!(profiles.is_empty());
    }

    #[tokio::test]
    async fn sqlite_stub_loads() {
        let store = SqliteProfileStore::memory_stub();
        let profiles = store.load_profiles().await.unwrap();
        assert!(profiles.is_empty());
    }

    #[test]
    fn vault_config_defaults() {
        let cfg = VaultConfig::default();
        assert!(cfg.enabled);
    }
}
