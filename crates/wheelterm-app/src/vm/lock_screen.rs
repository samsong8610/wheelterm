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
        keyring_only: bool,
    ) -> LockUnlockOutcome {
        if keyring_only {
            self.locked = false;
            self.touch_activity();
            return LockUnlockOutcome::KeyringOnlyDegraded;
        }
        let Some(v) = vault else {
            return LockUnlockOutcome::NoVault;
        };
        if v.unlock(password).is_err() {
            return LockUnlockOutcome::WrongPassword;
        }
        self.locked = false;
        self.touch_activity();
        LockUnlockOutcome::Unlocked
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockUnlockOutcome {
    Unlocked,
    WrongPassword,
    /// App locked while only system keyring is used (no encrypted vault file).
    KeyringOnlyDegraded,
    NoVault,
}

impl LockUnlockOutcome {
    pub fn is_success(&self) -> bool {
        matches!(self, Self::Unlocked | Self::KeyringOnlyDegraded)
    }
}

/// Global keystroke routing while the lock / startup-unlock overlay is visible.
///
/// The overlay password input handles typing and backspace itself; the app-wide
/// handler must not mutate the field value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockOverlayKeystrokeAction {
    AttemptUnlock,
    ConsumeOnly,
}

pub fn lock_overlay_keystroke_action(key: &str) -> LockOverlayKeystrokeAction {
    if key == "enter" {
        LockOverlayKeystrokeAction::AttemptUnlock
    } else {
        LockOverlayKeystrokeAction::ConsumeOnly
    }
}

pub fn lock_overlay_should_focus_password(show_lock: bool, keyring_only: bool) -> bool {
    show_lock && !keyring_only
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
        assert_eq!(
            lock.try_unlock("secret", Some(&vault), false),
            LockUnlockOutcome::Unlocked
        );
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
        assert_eq!(
            lock.try_unlock("wrong", Some(&vault), false),
            LockUnlockOutcome::WrongPassword
        );
        assert!(lock.is_locked());
    }

    #[test]
    fn keyring_only_unlock_is_degraded_without_vault() {
        let mut lock = LockScreenController::new(LockScreenConfig::default());
        lock.lock_manual(None);
        assert_eq!(
            lock.try_unlock("", None, true),
            LockUnlockOutcome::KeyringOnlyDegraded
        );
        assert!(!lock.is_locked());
    }

    #[test]
    fn lock_overlay_enter_submits_other_keys_are_consumed_without_mutation() {
        assert_eq!(
            lock_overlay_keystroke_action("enter"),
            LockOverlayKeystrokeAction::AttemptUnlock
        );
        for key in ["escape", "backspace", "a", "space", "tab"] {
            assert_eq!(
                lock_overlay_keystroke_action(key),
                LockOverlayKeystrokeAction::ConsumeOnly,
                "key {key}"
            );
        }
    }

    #[test]
    fn lock_overlay_password_focus_when_unlock_field_shown() {
        assert!(!lock_overlay_should_focus_password(false, false));
        assert!(!lock_overlay_should_focus_password(true, true));
        assert!(lock_overlay_should_focus_password(true, false));
    }
}
