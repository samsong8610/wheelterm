//! Unified WheelTerm data, log, and config directory layout (`wheelterm_paths`).

use std::path::{Path, PathBuf};

/// Resolved on-disk layout for WheelTerm (data + log subdirectories).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WheeltermPaths {
    pub root: PathBuf,
    /// `true` when Windows could not use the executable directory and fell back to `%LOCALAPPDATA%\wheelterm`.
    pub windows_readonly_exe_fallback: bool,
}

impl WheeltermPaths {
    pub fn resolve() -> std::io::Result<Self> {
        let (root, windows_readonly_exe_fallback) = resolve_root()?;
        Ok(Self {
            root,
            windows_readonly_exe_fallback,
        })
    }

    /// Override root (unit tests).
    pub fn with_root(root: PathBuf) -> Self {
        Self {
            root,
            windows_readonly_exe_fallback: false,
        }
    }

    pub fn logs_app_dir(&self) -> PathBuf {
        self.root.join("logs").join("app")
    }

    pub fn logs_crashes_dir(&self) -> PathBuf {
        self.root.join("logs").join("crashes")
    }

    pub fn logs_sessions_dir(&self) -> PathBuf {
        self.root.join("logs").join("sessions")
    }

    pub fn profiles_db_path(&self) -> PathBuf {
        self.root.join("profiles.db")
    }

    pub fn vault_path(&self) -> PathBuf {
        self.root.join("secrets.vault.json")
    }

    pub fn known_hosts_path(&self) -> PathBuf {
        self.root.join("known_hosts")
    }

    pub fn default_session_log_path(&self) -> PathBuf {
        self.logs_sessions_dir().join("active-session.log")
    }

    /// Directory for custom `.json` / `.toml` theme files (created on demand).
    pub fn themes_dir(&self) -> PathBuf {
        #[cfg(windows)]
        {
            if self.windows_readonly_exe_fallback {
                return self.root.join("themes");
            }
            if let Ok(exe) = std::env::current_exe() {
                if let Some(parent) = exe.parent() {
                    return parent.join("themes");
                }
            }
            self.root.join("themes")
        }
        #[cfg(not(windows))]
        {
            self.root.join("themes")
        }
    }
}

fn resolve_root() -> std::io::Result<(PathBuf, bool)> {
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                if is_directory_writable(parent) {
                    return Ok((parent.to_path_buf(), false));
                }
                if let Some(local) = dirs::data_local_dir() {
                    return Ok((local.join("wheelterm"), true));
                }
            }
        }
        let fallback = dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("wheelterm");
        Ok((fallback, true))
    }

    #[cfg(not(windows))]
    {
        let root = dirs::data_local_dir()
            .or_else(dirs::data_dir)
            .unwrap_or_else(std::env::temp_dir)
            .join("wheelterm");
        Ok((root, false))
    }
}

/// Returns whether `path` exists as a directory (or can be created) and accepts a new file write.
pub fn is_directory_writable(path: &Path) -> bool {
    if std::fs::create_dir_all(path).is_err() {
        return false;
    }
    let probe = path.join(format!(".wheelterm-write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

const LOG_RETENTION_DAYS: u64 = 14;

/// Remove files under `dir` whose last modification is older than [`LOG_RETENTION_DAYS`] days.
pub fn purge_logs_older_than_retention(dir: &Path, retention_days: u64) -> std::io::Result<usize> {
    if !dir.is_dir() {
        return Ok(0);
    }
    let cutoff = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(retention_days * 86_400))
        .unwrap_or(std::time::UNIX_EPOCH);
    let mut removed = 0usize;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        if modified < cutoff && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Purge expired app + crash logs (14-day retention).
pub fn purge_stale_logs(paths: &WheeltermPaths) -> std::io::Result<()> {
    let _ = purge_logs_older_than_retention(&paths.logs_app_dir(), LOG_RETENTION_DAYS)?;
    let _ = purge_logs_older_than_retention(&paths.logs_crashes_dir(), LOG_RETENTION_DAYS)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn writable_dir_accepts_probe_file() {
        let dir = tempdir().unwrap();
        assert!(is_directory_writable(dir.path()));
    }

    #[test]
    fn subdirectories_under_root() {
        let root = tempdir().unwrap();
        let paths = WheeltermPaths::with_root(root.path().to_path_buf());
        assert_eq!(paths.logs_app_dir(), root.path().join("logs").join("app"));
        assert_eq!(paths.known_hosts_path(), root.path().join("known_hosts"));
        #[cfg(not(windows))]
        assert_eq!(paths.themes_dir(), root.path().join("themes"));
        #[cfg(windows)]
        assert!(paths.themes_dir().ends_with("themes"));
    }

    #[test]
    fn purge_keeps_recent_files() {
        let dir = tempdir().unwrap();
        let f = dir.path().join("recent.log");
        fs::write(&f, b"ok").unwrap();
        assert_eq!(
            purge_logs_older_than_retention(dir.path(), LOG_RETENTION_DAYS).unwrap(),
            0
        );
        assert!(f.exists());
    }

    #[test]
    fn purge_missing_dir_is_noop() {
        let dir = tempdir().unwrap();
        let missing = dir.path().join("no-such-dir");
        assert_eq!(purge_logs_older_than_retention(&missing, 14).unwrap(), 0);
    }

    #[test]
    fn resolve_paths_on_unix_reports_no_exe_fallback() {
        let paths = WheeltermPaths::resolve().expect("resolve paths");
        #[cfg(not(windows))]
        assert!(!paths.windows_readonly_exe_fallback);
    }

    #[test]
    fn readonly_directory_fails_writability() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = tempdir().unwrap();
            let sub = dir.path().join("ro");
            fs::create_dir(&sub).unwrap();
            let mut perms = fs::metadata(&sub).unwrap().permissions();
            perms.set_mode(0o555);
            fs::set_permissions(&sub, perms).unwrap();
            assert!(!is_directory_writable(&sub));
        }
    }
}
