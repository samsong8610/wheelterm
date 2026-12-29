//! `--doctor` environment self-check (no secrets in output).

use std::path::Path;

use wheelterm_core::{is_directory_writable, WheeltermPaths};
use wheelterm_transport_serial::list_available_ports;

pub fn run_doctor(paths: &WheeltermPaths) -> String {
    let mut lines = Vec::new();
    lines.push(String::from("WheelTerm doctor"));
    lines.push(format!("os: {}", std::env::consts::OS));
    lines.push(format!("arch: {}", std::env::consts::ARCH));
    lines.push(format!("data_root: {}", paths.root.display()));
    lines.push(format!(
        "data_root_writable: {}",
        is_directory_writable(&paths.root)
    ));
    lines.push(format!(
        "windows_readonly_exe_fallback: {}",
        paths.windows_readonly_exe_fallback
    ));

    lines.push(format!(
        "profiles_db: {} (exists: {})",
        paths.profiles_db_path().display(),
        path_exists(&paths.profiles_db_path())
    ));
    lines.push(format!(
        "vault_file: {} (exists: {})",
        paths.vault_path().display(),
        path_exists(&paths.vault_path())
    ));
    lines.push(format!(
        "known_hosts: {} (exists: {})",
        paths.known_hosts_path().display(),
        path_exists(&paths.known_hosts_path())
    ));
    lines.push(format!("app_log_dir: {}", paths.logs_app_dir().display()));
    lines.push(format!(
        "crash_log_dir: {}",
        paths.logs_crashes_dir().display()
    ));
    lines.push(format!(
        "session_log_dir: {}",
        paths.logs_sessions_dir().display()
    ));

    lines.push(format!("ssh_agent: {}", probe_ssh_agent()));
    lines.push(format!(
        "serial_ports_available: {}",
        list_available_ports().len()
    ));

    let report = lines.join("\n");
    debug_assert!(!report.to_ascii_lowercase().contains("password"));
    debug_assert!(!report.to_ascii_lowercase().contains("passphrase"));
    report
}

fn path_exists(path: &Path) -> bool {
    path.is_file()
}

fn probe_ssh_agent() -> String {
    #[cfg(unix)]
    {
        match std::env::var_os("SSH_AUTH_SOCK") {
            Some(sock) => format!("SSH_AUTH_SOCK set ({})", sock.to_string_lossy()),
            None => String::from("SSH_AUTH_SOCK not set"),
        }
    }
    #[cfg(windows)]
    {
        use std::fs::OpenOptions;
        const OPENSSH_PIPE: &str = r"\\.\pipe\openssh-ssh-agent";
        match OpenOptions::new().read(true).open(OPENSSH_PIPE) {
            Ok(_) => format!("OpenSSH agent pipe reachable ({OPENSSH_PIPE})"),
            Err(err) => format!("OpenSSH agent pipe not reachable: {err}"),
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        String::from("unknown platform")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn doctor_report_has_no_credential_keywords() {
        let dir = tempdir().unwrap();
        let paths = WheeltermPaths::with_root(dir.path().to_path_buf());
        let report = run_doctor(&paths);
        let lower = report.to_ascii_lowercase();
        assert!(!lower.contains("password"));
        assert!(!lower.contains("passphrase"));
        assert!(!lower.contains("private key"));
        assert!(report.contains("data_root:"));
    }
}
