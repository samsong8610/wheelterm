//! Headless UI shell policy (theme, first-run overlays).

use super::vault_gate::VaultGateState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiShellConfig {
    pub theme: ShellThemeMode,
}

impl Default for UiShellConfig {
    fn default() -> Self {
        Self {
            theme: ShellThemeMode::Dark,
        }
    }
}

impl VaultGateState {
    /// True when the first-run vault master-password modal must cover the main window.
    pub fn vault_setup_visible(&self) -> bool {
        self.needs_initial_setup()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn default_shell_uses_dark_theme() {
        assert_eq!(UiShellConfig::default().theme, ShellThemeMode::Dark);
    }

    #[test]
    fn fresh_data_dir_shows_vault_setup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.vault.json");
        let gate = VaultGateState::detect(path.as_path());
        assert!(gate.vault_setup_visible());
    }

    #[test]
    fn existing_vault_hides_setup_overlay() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.vault.json");
        std::fs::write(&path, "{}").unwrap();
        let gate = VaultGateState::detect(&path);
        assert!(!gate.vault_setup_visible());
    }
}
