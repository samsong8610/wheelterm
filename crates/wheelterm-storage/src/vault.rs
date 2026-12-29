//! Master-password vault (Argon2id + ChaCha20Poly1305) for portable secrets.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use argon2::{Algorithm, Argon2, Params, Version};
use async_trait::async_trait;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use wheelterm_core::{CoreError, CoreResult};

use crate::SecretStore;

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

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VaultFile {
    version: u32,
    salt: String,
    ciphertext: String,
}

#[derive(Serialize, Deserialize)]
struct VaultPayload {
    secrets: HashMap<String, String>,
}

#[derive(Zeroize, ZeroizeOnDrop)]
struct MasterKey([u8; 32]);

impl std::fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<master-key>")
    }
}

pub struct EncryptedVaultSecretStore {
    path: PathBuf,
    config: VaultConfig,
    state: Mutex<VaultState>,
}

#[derive(Default, Debug)]
struct VaultState {
    unlocked: bool,
    key: Option<MasterKey>,
    secrets: HashMap<String, Vec<u8>>,
}

impl EncryptedVaultSecretStore {
    pub fn new(path: impl AsRef<Path>, config: VaultConfig) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            config,
            state: Mutex::new(VaultState::default()),
        }
    }

    pub fn config(&self) -> &VaultConfig {
        &self.config
    }

    pub fn is_unlocked(&self) -> bool {
        self.state.lock().map(|s| s.unlocked).unwrap_or(false)
    }

    pub fn vault_file_exists(&self) -> bool {
        self.path.exists()
    }

    pub fn create_with_password(&self, master_password: &str) -> CoreResult<()> {
        let salt = random_bytes(16);
        let key = derive_key(master_password, &salt, &self.config)?;
        let payload = VaultPayload {
            secrets: HashMap::new(),
        };
        self.write_vault_file(&key, &salt, &payload)?;
        let mut state = self.lock_state()?;
        state.key = Some(key);
        state.secrets.clear();
        state.unlocked = true;
        Ok(())
    }

    pub fn unlock(&self, master_password: &str) -> CoreResult<()> {
        let file = fs::read_to_string(&self.path)
            .map_err(|e| CoreError::Storage(format!("read vault: {e}")))?;
        let vault: VaultFile = serde_json::from_str(&file)
            .map_err(|e| CoreError::Storage(format!("vault json: {e}")))?;
        let salt = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &vault.salt)
            .map_err(|e| CoreError::Storage(format!("vault salt: {e}")))?;
        let key = derive_key(master_password, &salt, &self.config)?;
        let ciphertext = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            &vault.ciphertext,
        )
        .map_err(|e| CoreError::Storage(format!("vault ciphertext: {e}")))?;
        let plaintext = decrypt(&key, &ciphertext)?;
        let payload: VaultPayload =
            serde_json::from_slice(&plaintext).map_err(|_| CoreError::InvalidVaultPassphrase)?;
        let mut secrets = HashMap::new();
        for (k, v) in payload.secrets.clone() {
            let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, v)
                .map_err(|e| CoreError::Storage(format!("secret decode: {e}")))?;
            secrets.insert(k, bytes);
        }
        let mut state = self.lock_state()?;
        state.key = Some(key);
        state.secrets = secrets;
        state.unlocked = true;
        Ok(())
    }

    pub fn lock(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.unlocked = false;
            state.key = None;
            state.secrets.clear();
        }
    }

    pub fn change_master_password(&self, old_password: &str, new_password: &str) -> CoreResult<()> {
        if !self.is_unlocked() {
            self.unlock(old_password)?;
        } else {
            // verify old password matches on-disk vault
            self.unlock(old_password)?;
        }
        let secrets = self.lock_state()?.secrets.clone();
        let salt = random_bytes(16);
        let key = derive_key(new_password, &salt, &self.config)?;
        let payload = VaultPayload {
            secrets: secrets
                .iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, v),
                    )
                })
                .collect(),
        };
        self.write_vault_file(&key, &salt, &payload)?;
        let mut state = self.lock_state()?;
        state.key = Some(key);
        Ok(())
    }

    fn write_vault_file(
        &self,
        key: &MasterKey,
        salt: &[u8],
        payload: &VaultPayload,
    ) -> CoreResult<()> {
        let json = serde_json::to_vec(payload)
            .map_err(|e| CoreError::Storage(format!("payload json: {e}")))?;
        let ciphertext = encrypt(key, &json)?;
        let file = VaultFile {
            version: 1,
            salt: base64::Engine::encode(&base64::engine::general_purpose::STANDARD, salt),
            ciphertext: base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                ciphertext,
            ),
        };
        let serialized = serde_json::to_string_pretty(&file)
            .map_err(|e| CoreError::Storage(format!("vault serialize: {e}")))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| CoreError::Storage(format!("mkdir: {e}")))?;
        }
        fs::write(&self.path, serialized)
            .map_err(|e| CoreError::Storage(format!("write vault: {e}")))
    }

    fn persist_unlocked(&self) -> CoreResult<()> {
        let secrets_snapshot = {
            let state = self.lock_state()?;
            if !state.unlocked {
                return Err(CoreError::VaultLocked);
            }
            state.secrets.clone()
        };
        let key_bytes = {
            let state = self.lock_state()?;
            state
                .key
                .as_ref()
                .map(|k| k.0)
                .ok_or(CoreError::VaultLocked)?
        };
        let key = MasterKey(key_bytes);
        let file = fs::read_to_string(&self.path)
            .map_err(|e| CoreError::Storage(format!("read vault: {e}")))?;
        let vault: VaultFile = serde_json::from_str(&file)
            .map_err(|e| CoreError::Storage(format!("vault json: {e}")))?;
        let salt = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &vault.salt)
            .map_err(|e| CoreError::Storage(format!("vault salt: {e}")))?;
        let payload = VaultPayload {
            secrets: secrets_snapshot
                .iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, v),
                    )
                })
                .collect(),
        };
        self.write_vault_file(&key, &salt, &payload)
    }

    fn lock_state(&self) -> CoreResult<std::sync::MutexGuard<'_, VaultState>> {
        self.state
            .lock()
            .map_err(|_| CoreError::Storage("vault lock poisoned".into()))
    }
}

#[async_trait]
impl SecretStore for EncryptedVaultSecretStore {
    async fn set_secret(&self, key: &str, value: &[u8]) -> CoreResult<()> {
        {
            let mut state = self.lock_state()?;
            if !state.unlocked {
                return Err(CoreError::VaultLocked);
            }
            state.secrets.insert(key.to_string(), value.to_vec());
        }
        self.persist_unlocked()
    }

    async fn get_secret(&self, key: &str) -> CoreResult<Option<Vec<u8>>> {
        let state = self.lock_state()?;
        if !state.unlocked {
            return Err(CoreError::VaultLocked);
        }
        Ok(state.secrets.get(key).cloned())
    }

    async fn delete_secret(&self, key: &str) -> CoreResult<()> {
        {
            let mut state = self.lock_state()?;
            if !state.unlocked {
                return Err(CoreError::VaultLocked);
            }
            state.secrets.remove(key);
        }
        self.persist_unlocked()
    }
}

/// Legacy placeholder kept for API compatibility with Phase 0 stubs.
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

fn derive_key(password: &str, salt: &[u8], config: &VaultConfig) -> CoreResult<MasterKey> {
    let params = Params::new(config.kdf_memory_kib, config.kdf_iterations, 1, Some(32))
        .map_err(|e| CoreError::Storage(format!("argon2 params: {e}")))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut output = [0u8; 32];
    argon
        .hash_password_into(password.as_bytes(), salt, &mut output)
        .map_err(|e| CoreError::Storage(format!("argon2: {e}")))?;
    Ok(MasterKey(output))
}

fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    rand::rng().fill_bytes(&mut buf);
    buf
}

fn encrypt(key: &MasterKey, plaintext: &[u8]) -> CoreResult<Vec<u8>> {
    let cipher = ChaCha20Poly1305::new_from_slice(&key.0)
        .map_err(|e| CoreError::Storage(format!("cipher: {e}")))?;
    let mut nonce_bytes = [0u8; 12];
    rand::rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let mut out = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| CoreError::Storage(format!("encrypt: {e}")))?;
    let mut packed = nonce_bytes.to_vec();
    packed.append(&mut out);
    Ok(packed)
}

fn decrypt(key: &MasterKey, packed: &[u8]) -> CoreResult<Vec<u8>> {
    if packed.len() < 12 {
        return Err(CoreError::InvalidVaultPassphrase);
    }
    let (nonce_bytes, ciphertext) = packed.split_at(12);
    let cipher = ChaCha20Poly1305::new_from_slice(&key.0)
        .map_err(|e| CoreError::Storage(format!("cipher: {e}")))?;
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| CoreError::InvalidVaultPassphrase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[tokio::test]
    async fn vault_unlock_wrong_password_rejected() {
        let file = NamedTempFile::new().unwrap();
        let store = EncryptedVaultSecretStore::new(file.path(), VaultConfig::default());
        store.create_with_password("correct horse").unwrap();
        store.lock();
        let err = store.unlock("wrong").unwrap_err();
        assert!(matches!(err, CoreError::InvalidVaultPassphrase));
    }

    #[tokio::test]
    async fn locked_store_rejects_reads() {
        let file = NamedTempFile::new().unwrap();
        let store = EncryptedVaultSecretStore::new(file.path(), VaultConfig::default());
        store.create_with_password("pw").unwrap();
        store.lock();
        let err = store.get_secret("k").await.unwrap_err();
        assert!(matches!(err, CoreError::VaultLocked));
    }

    #[tokio::test]
    async fn change_password_reencrypts_and_persists() {
        let file = NamedTempFile::new().unwrap();
        let path = file.path().to_path_buf();
        let store = EncryptedVaultSecretStore::new(path.clone(), VaultConfig::default());
        store.create_with_password("old").unwrap();
        store.set_secret("token", b"abc").await.unwrap();
        store.change_master_password("old", "new").unwrap();
        store.lock();
        store.unlock("new").unwrap();
        let value = store.get_secret("token").await.unwrap();
        assert_eq!(value.as_deref(), Some(b"abc".as_slice()));
        store.lock();
        assert!(store.unlock("old").is_err());
    }
}
