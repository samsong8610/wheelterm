//! OS keychain-backed secret storage.

use async_trait::async_trait;
use keyring::Entry;

use wheelterm_core::{CoreError, CoreResult};

use crate::SecretStore;

#[derive(Debug, Clone)]
pub struct KeyringSecretStore {
    service: String,
}

impl KeyringSecretStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, key: &str) -> CoreResult<Entry> {
        Entry::new(&self.service, key)
            .map_err(|e| CoreError::Storage(format!("keyring entry: {e}")))
    }
}

#[async_trait]
impl SecretStore for KeyringSecretStore {
    async fn set_secret(&self, key: &str, value: &[u8]) -> CoreResult<()> {
        let entry = self.entry(key)?;
        let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, value);
        entry
            .set_password(&encoded)
            .map_err(|e| CoreError::Storage(format!("keyring set: {e}")))
    }

    async fn get_secret(&self, key: &str) -> CoreResult<Option<Vec<u8>>> {
        let entry = self.entry(key)?;
        match entry.get_password() {
            Ok(encoded) => {
                let bytes =
                    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded)
                        .map_err(|e| CoreError::Storage(format!("keyring decode: {e}")))?;
                Ok(Some(bytes))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CoreError::Storage(format!("keyring get: {e}"))),
        }
    }

    async fn delete_secret(&self, key: &str) -> CoreResult<()> {
        let entry = self.entry(key)?;
        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CoreError::Storage(format!("keyring delete: {e}"))),
        }
    }
}
