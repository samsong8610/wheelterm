//! Vault bootstrap, unlock gating, and change-password orchestration (headless).

use std::path::Path;

use wheelterm_storage::EncryptedVaultSecretStore;

use crate::vm::vault_password::{validate_new_vault_password, VaultPasswordIssue};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalVaultChoice {
    /// First run: user has not chosen vault vs keyring-only.
    Undecided,
    /// User created or will use `secrets.vault.json`.
    LocalVault,
    /// User opted out of the encrypted vault file.
    KeyringOnly,
}

#[derive(Debug, Clone)]
pub struct VaultGateState {
    pub choice: LocalVaultChoice,
    pub vault_file_exists: bool,
}

impl VaultGateState {
    pub fn detect(vault_path: &Path) -> Self {
        Self {
            choice: if vault_path.exists() {
                LocalVaultChoice::LocalVault
            } else {
                LocalVaultChoice::Undecided
            },
            vault_file_exists: vault_path.exists(),
        }
    }

    pub fn needs_initial_setup(&self) -> bool {
        !self.vault_file_exists && self.choice == LocalVaultChoice::Undecided
    }

    pub fn uses_local_vault(&self) -> bool {
        self.vault_file_exists || self.choice == LocalVaultChoice::LocalVault
    }

    pub fn keyring_only(&self) -> bool {
        self.choice == LocalVaultChoice::KeyringOnly
    }

    /// Main UI is blocked until setup completes or an existing vault is unlocked.
    pub fn blocks_until_ready(&self, vault_unlocked: bool) -> bool {
        if self.needs_initial_setup() {
            return true;
        }
        if self.vault_file_exists && !vault_unlocked {
            return true;
        }
        false
    }

    pub fn apply_keyring_only_skip(&mut self) {
        self.choice = LocalVaultChoice::KeyringOnly;
    }

    pub fn apply_vault_created(&mut self) {
        self.choice = LocalVaultChoice::LocalVault;
        self.vault_file_exists = true;
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum VaultOperationError {
    Validation(VaultPasswordIssue),
    Storage(String),
}

impl From<wheelterm_core::CoreError> for VaultOperationError {
    fn from(value: wheelterm_core::CoreError) -> Self {
        Self::Storage(value.to_string())
    }
}

pub fn create_vault_with_validated_password(
    store: &EncryptedVaultSecretStore,
    password: &str,
    confirm: &str,
) -> Result<(), VaultOperationError> {
    validate_new_vault_password(password, confirm).map_err(VaultOperationError::Validation)?;
    store
        .create_with_password(password)
        .map_err(VaultOperationError::from)
}

pub fn change_vault_password_validated(
    store: &EncryptedVaultSecretStore,
    current: &str,
    new_password: &str,
    confirm: &str,
) -> Result<(), VaultOperationError> {
    if current.trim().is_empty() {
        return Err(VaultOperationError::Validation(VaultPasswordIssue::Empty));
    }
    validate_new_vault_password(new_password, confirm).map_err(VaultOperationError::Validation)?;
    store
        .change_master_password(current, new_password)
        .map_err(VaultOperationError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use wheelterm_storage::{SecretStore, VaultConfig};

    #[test]
    fn uninitialized_state_blocks_until_choice() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("secrets.vault.json");
        let gate = VaultGateState::detect(&path);
        assert!(gate.needs_initial_setup());
        assert!(gate.blocks_until_ready(false));
    }

    #[test]
    fn create_rejects_invalid_then_succeeds() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let store = EncryptedVaultSecretStore::new(&path, VaultConfig::default());
        assert!(matches!(
            create_vault_with_validated_password(&store, "x", "x"),
            Err(VaultOperationError::Validation(
                VaultPasswordIssue::TooShort { .. }
            ))
        ));
        assert!(matches!(
            create_vault_with_validated_password(&store, "aaaaaaaa", "bbbbbbbb"),
            Err(VaultOperationError::Validation(
                VaultPasswordIssue::ConfirmMismatch
            ))
        ));
        create_vault_with_validated_password(&store, "first-pass", "first-pass").unwrap();
        assert!(path.exists());
        assert!(store.is_unlocked());
    }

    #[test]
    fn lock_unlock_wrong_and_correct_password() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let store = EncryptedVaultSecretStore::new(&path, VaultConfig::default());
        create_vault_with_validated_password(&store, "my-password", "my-password").unwrap();
        store.lock();
        assert!(!store.is_unlocked());
        assert!(store.unlock("wrong-pass").is_err());
        store.unlock("my-password").unwrap();
        assert!(store.is_unlocked());
    }

    #[test]
    fn change_password_invalidates_old() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let store = EncryptedVaultSecretStore::new(&path, VaultConfig::default());
        create_vault_with_validated_password(&store, "old-secret", "old-secret").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            store.set_secret("k", b"v").await.unwrap();
        });
        change_vault_password_validated(&store, "old-secret", "new-secret", "new-secret").unwrap();
        store.lock();
        assert!(store.unlock("old-secret").is_err());
        store.unlock("new-secret").unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let value = rt.block_on(async { store.get_secret("k").await.unwrap() });
        assert_eq!(value.as_deref(), Some(b"v".as_slice()));
    }

    #[test]
    fn keyring_only_skip_does_not_create_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("secrets.vault.json");
        let mut gate = VaultGateState::detect(&path);
        gate.apply_keyring_only_skip();
        assert!(!path.exists());
        assert!(gate.keyring_only());
        assert!(!gate.blocks_until_ready(false));
    }
}
