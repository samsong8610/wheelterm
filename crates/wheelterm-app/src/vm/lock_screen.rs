//! Application lock screen with idle timeout and encrypted vault coordination.

use std::time::{Duration, Instant};

use wheelterm_storage::EncryptedVaultSecretStore;

#[derive(Debug, Clone)]
pub struct LockScreenConfig {
    pub idle_timeout: Option<Duration>,
}

impl Default for LockScreenConfig {
    fn default() -> Self {
        Self {
            idle_timeout: Some(Duration::from_secs(900)),
        }
    }
}

#[derive(Debug)]
pub struct LockScreenController {
    config: LockScreenConfig,
    locked: bool,
    last_activity: Instant,
}

impl LockScreenController {
    pub fn new(config: LockScreenConfig) -> Self {
        Self {
            config,
            locked: false,
            last_activity: Instant::now(),
        }
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn touch_activity(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn lock_manual(&mut self, vault: Option<&EncryptedVaultSecretStore>) {
        self.locked = true;
        if let Some(v) = vault {
            v.lock();
        }
    }

    pub fn tick_idle(&mut self, vault: Option<&EncryptedVaultSecretStore>) -> bool {
        if self.locked {
            return false;
        }
        let Some(timeout) = self.config.idle_timeout else {
            return false;
        };
        if self.last_activity.elapsed() >= timeout {
            self.lock_manual(vault);
            return true;
        }
        false
    }

    pub fn try_unlock(
        &mut self,
        password: &str,
        vault: Option<&EncryptedVaultSecretStore>,
    ) -> bool {
        let Some(v) = vault else {
            return false;
        };
        if v.unlock(password).is_err() {
            return false;
        }
        self.locked = false;
        self.touch_activity();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use wheelterm_storage::VaultConfig;

    #[test]
    fn manual_lock_and_unlock() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let vault = EncryptedVaultSecretStore::new(path, VaultConfig::default());
        vault.create_with_password("secret").unwrap();
        let mut lock = LockScreenController::new(LockScreenConfig { idle_timeout: None });
        lock.lock_manual(Some(&vault));
        assert!(lock.is_locked());
        assert!(!vault.is_unlocked());
        assert!(lock.try_unlock("secret", Some(&vault)));
        assert!(!lock.is_locked());
        assert!(vault.is_unlocked());
    }

    #[test]
    fn idle_timeout_auto_locks() {
        let mut lock = LockScreenController::new(LockScreenConfig {
            idle_timeout: Some(Duration::from_millis(1)),
        });
        std::thread::sleep(Duration::from_millis(5));
        assert!(lock.tick_idle(None));
        assert!(lock.is_locked());
    }

    #[test]
    fn bad_password_keeps_locked() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let vault = EncryptedVaultSecretStore::new(path, VaultConfig::default());
        vault.create_with_password("ok").unwrap();
        let mut lock = LockScreenController::new(LockScreenConfig::default());
        lock.lock_manual(Some(&vault));
        assert!(!lock.try_unlock("wrong", Some(&vault)));
        assert!(lock.is_locked());
    }
}
