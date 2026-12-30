//! Sanitized diagnostics bundle export (`.zip`).

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::Local;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use wheelterm_core::WheeltermPaths;

use crate::cli::version_report;
use crate::doctor;

pub const DIAGNOSTICS_LOG_DAYS: u64 = 7;

/// Returns whether `file` under `paths.root()` may be included in a diagnostics zip.
pub fn bundle_entry_allowed(paths: &WheeltermPaths, file: &Path) -> bool {
    let root = paths.root.as_path();
    let rel = match file.strip_prefix(root) {
        Ok(r) => r,
        Err(_) => return false,
    };
    let rel_str = rel.to_string_lossy().replace('\\', "/");
    if rel_str.is_empty() {
        return false;
    }
    let base = rel.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if matches!(base, "profiles.db" | "secrets.vault.json" | "known_hosts") {
        return false;
    }
    if rel_str == "profiles.db" || rel_str == "secrets.vault.json" || rel_str == "known_hosts" {
        return false;
    }
    if rel_str.starts_with("logs/sessions/") {
        return false;
    }
    if base.ends_with(".key") || base.ends_with(".pem") {
        return false;
    }
    true
}

fn within_log_window(modified: SystemTime, now: SystemTime, days: u64) -> bool {
    let cutoff = now
        .checked_sub(std::time::Duration::from_secs(days * 86_400))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    modified >= cutoff
}

fn add_file_to_zip(
    writer: &mut ZipWriter<File>,
    root: &Path,
    file: &Path,
    options: SimpleFileOptions,
) -> std::io::Result<()> {
    let rel = file
        .strip_prefix(root)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "path outside root"))?;
    let name = rel.to_string_lossy().replace('\\', "/");
    writer.start_file(name, options)?;
    let mut f = File::open(file)?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    writer.write_all(&buf)?;
    Ok(())
}

fn collect_recent_log_files(dir: &Path, now: SystemTime, out: &mut Vec<PathBuf>) {
    if !dir.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if within_log_window(modified, now, DIAGNOSTICS_LOG_DAYS) {
            out.push(path);
        }
    }
}

pub fn diagnostics_zip_name(now: &chrono::DateTime<Local>) -> String {
    format!("wheelterm-diagnostics-{}.zip", now.format("%Y%m%d-%H%M%S"))
}

/// Build `<root>/wheelterm-diagnostics-YYYYMMDD-HHMMSS.zip` with version, doctor, and recent logs.
pub fn export_diagnostics_bundle(paths: &WheeltermPaths) -> std::io::Result<PathBuf> {
    let now = SystemTime::now();
    let zip_path = paths.root.join(diagnostics_zip_name(&Local::now()));
    let file = File::create(&zip_path)?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let version_body = version_report();
    writer.start_file("version.txt", options)?;
    writer.write_all(version_body.as_bytes())?;

    let doctor_body = doctor::run_doctor(paths);
    writer.start_file("doctor.txt", options)?;
    writer.write_all(doctor_body.as_bytes())?;

    let mut logs = Vec::new();
    collect_recent_log_files(&paths.logs_app_dir(), now, &mut logs);
    collect_recent_log_files(&paths.logs_crashes_dir(), now, &mut logs);

    for path in logs {
        if !bundle_entry_allowed(paths, &path) {
            continue;
        }
        add_file_to_zip(&mut writer, &paths.root, &path, options)?;
    }

    writer.finish()?;
    Ok(zip_path)
}

/// Read zip entry names (for unit tests).
#[cfg(test)]
pub fn zip_entry_names(zip_path: &Path) -> std::io::Result<Vec<String>> {
    use zip::ZipArchive;
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut names = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        names.push(entry.name().to_string());
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use super::*;
    use tempfile::tempdir;

    fn touch_old(path: &Path) {
        use std::fs::OpenOptions;
        fs::write(path, b"old").unwrap();
        let old = SystemTime::now()
            .checked_sub(Duration::from_secs(8 * 86_400))
            .unwrap();
        if let Ok(f) = OpenOptions::new().write(true).open(path) {
            let _ = f.set_modified(old);
        }
    }

    #[test]
    fn sensitive_files_never_in_bundle() {
        let dir = tempdir().unwrap();
        let paths = WheeltermPaths::with_root(dir.path().to_path_buf());
        fs::create_dir_all(paths.logs_app_dir()).unwrap();
        fs::create_dir_all(paths.logs_crashes_dir()).unwrap();
        fs::create_dir_all(paths.logs_sessions_dir()).unwrap();

        fs::write(paths.profiles_db_path(), b"db").unwrap();
        fs::write(paths.vault_path(), b"vault").unwrap();
        fs::write(paths.known_hosts_path(), b"hosts").unwrap();
        fs::write(paths.logs_sessions_dir().join("secret.log"), b"session").unwrap();
        fs::write(dir.path().join("leak.key"), b"key").unwrap();
        fs::write(dir.path().join("leak.pem"), b"pem").unwrap();

        let recent_app = paths.logs_app_dir().join("wheelterm.2025-01-01");
        fs::write(&recent_app, b"recent app log").unwrap();

        let recent_crash = paths.logs_crashes_dir().join("crash-recent.log");
        fs::write(&recent_crash, b"crash").unwrap();

        let expired_log = paths.logs_app_dir().join("wheelterm.retention-expired");
        touch_old(&expired_log);

        assert!(!bundle_entry_allowed(&paths, &paths.profiles_db_path()));
        assert!(!bundle_entry_allowed(&paths, &paths.vault_path()));
        assert!(!bundle_entry_allowed(
            &paths,
            &paths.logs_sessions_dir().join("secret.log")
        ));
        assert!(!bundle_entry_allowed(&paths, &dir.path().join("leak.key")));

        let zip = export_diagnostics_bundle(&paths).expect("export");
        let names = zip_entry_names(&zip).expect("read zip");
        let joined = names.join("\n");
        assert!(joined.contains("version.txt"));
        assert!(joined.contains("doctor.txt"));
        assert!(names.iter().any(|n| n.contains("logs/app/")));
        assert!(names.iter().any(|n| n.contains("logs/crashes/")));
        assert!(!joined.contains("profiles.db"));
        assert!(!joined.contains("secrets.vault"));
        assert!(!joined.contains("known_hosts"));
        assert!(!joined.contains("logs/sessions/"));
        assert!(!joined.contains(".key"));
        assert!(!joined.contains(".pem"));
        assert!(!names
            .iter()
            .any(|n| n.contains("wheelterm.retention-expired")));
    }

    #[test]
    fn bundle_entry_allowed_allows_recent_logs() {
        let dir = tempdir().unwrap();
        let paths = WheeltermPaths::with_root(dir.path().to_path_buf());
        let log = paths.logs_app_dir().join("wheelterm.today");
        fs::create_dir_all(paths.logs_app_dir()).unwrap();
        fs::write(&log, b"x").unwrap();
        assert!(bundle_entry_allowed(&paths, &log));
    }
}
