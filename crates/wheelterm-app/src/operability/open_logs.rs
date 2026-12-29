//! Open the application log directory in the platform file manager (non-blocking).

use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};

/// Spawn a background thread that opens `path` in the system file manager.
/// Returns a handle whose `join` yields `true` when the launcher reported success.
pub fn spawn_open_logs_folder(path: PathBuf) -> JoinHandle<bool> {
    thread::spawn(move || open_logs_folder_blocking(&path))
}

fn open_logs_folder_blocking(path: &Path) -> bool {
    let _ = std::fs::create_dir_all(path);
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map(|_| true)
            .unwrap_or(false)
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map(|_| true)
            .unwrap_or(false)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| true)
            .unwrap_or(false)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = path;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocking_open_missing_dir_creates_then_uses_platform() {
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join("logs").join("app");
        // Platform launcher may fail in CI; we only assert the directory exists afterwards.
        let ok = open_logs_folder_blocking(&logs);
        assert!(logs.is_dir());
        let _ = ok;
    }
}
