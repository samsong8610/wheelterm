//! Panic hook, crash report files, and fatal startup UI.

use std::io::Write;
use std::panic;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use anyhow::Error as AnyhowError;
use chrono::Local;
use wheelterm_core::WheeltermPaths;

/// Full cause chain for dialogs and log summaries (anyhow `{:#}` display).
pub fn format_error_chain(err: &AnyhowError) -> String {
    format!("{err:#}")
}

/// Logs an anyhow error with both human-readable chain and debug representation.
pub fn log_error_chain(err: &AnyhowError, summary: &str, message: &'static str) {
    tracing::error!(
        %summary,
        error_chain = %format_error_chain(err),
        error_debug = ?err,
        "{message}"
    );
}

static PATHS: OnceLock<Arc<WheeltermPaths>> = OnceLock::new();

pub fn install_panic_hook(paths: WheeltermPaths) {
    let _ = PATHS.set(Arc::new(paths));
    panic::set_hook(Box::new(|info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| String::from("(non-text panic payload)"));

        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| String::from("unknown"));

        let thread = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_string();

        let backtrace = std::backtrace::Backtrace::force_capture();

        let paths = PATHS.get().cloned().unwrap_or_else(|| {
            Arc::new(WheeltermPaths::resolve().unwrap_or_else(|_| {
                WheeltermPaths::with_root(std::env::temp_dir().join("wheelterm"))
            }))
        });

        let crash_path = write_crash_report(
            &paths,
            &CrashReport {
                thread,
                payload,
                location,
                backtrace: format!("{backtrace}"),
            },
        );

        tracing::error!(
            crash_file = %crash_path.display(),
            "application panic — details written to crash log"
        );
    }));
}

#[derive(Debug, Clone)]
pub struct CrashReport {
    pub thread: String,
    pub payload: String,
    pub location: String,
    pub backtrace: String,
}

pub fn write_crash_report(paths: &WheeltermPaths, report: &CrashReport) -> PathBuf {
    let dir = paths.logs_crashes_dir();
    let _ = std::fs::create_dir_all(&dir);
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let path = dir.join(format!("crash-{stamp}.log"));

    let version = env!("CARGO_PKG_VERSION");
    let target = option_env!("WHEELTERM_TARGET").unwrap_or("unknown");
    let commit = option_env!("WHEELTERM_GIT_COMMIT").unwrap_or("unknown");

    let body = format!(
        "timestamp: {}\nversion: {version}\ncommit: {commit}\ntarget: {target}\nthread: {}\nlocation: {}\npanic: {}\n\nbacktrace:\n{}\n",
        Local::now().to_rfc3339(),
        report.thread,
        report.location,
        sanitize_panic_text(&report.payload),
        report.backtrace
    );

    if let Ok(mut file) = std::fs::File::create(&path) {
        let _ = file.write_all(body.as_bytes());
        let _ = file.sync_all();
    }

    path
}

/// Strip obvious secret-like substrings from panic text (defense in depth).
fn sanitize_panic_text(input: &str) -> String {
    let lowered = input.to_ascii_lowercase();
    if lowered.contains("password")
        || lowered.contains("passphrase")
        || lowered.contains("private key")
    {
        return String::from("(panic payload redacted — possible credential material)");
    }
    input.to_string()
}

#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub fn report_fatal_startup_error(
    summary: &str,
    paths: &WheeltermPaths,
    detail: Option<&AnyhowError>,
) {
    let app_log_dir = paths.logs_app_dir();
    let crash_dir = paths.logs_crashes_dir();
    let log_paths = format!(
        "App logs: {}\nCrash reports: {}",
        app_log_dir.display(),
        crash_dir.display()
    );
    let message = if let Some(err) = detail {
        let chain = format_error_chain(err);
        log_error_chain(err, summary, "fatal startup error");
        format!("{summary}\n\n{chain}\n\n{log_paths}")
    } else {
        tracing::error!(%summary, "fatal startup error");
        format!("{summary}\n\n{log_paths}")
    };
    show_fatal_dialog(&message);
}

#[cfg_attr(not(feature = "gui"), allow(dead_code))]
fn show_fatal_dialog(message: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

        let wide: Vec<u16> = std::ffi::OsStr::new(message)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let title: Vec<u16> = "WheelTerm — startup failed"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                wide.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }

    #[cfg(not(windows))]
    {
        eprintln!("WheelTerm fatal error:\n{message}");
    }
}

#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub fn flush_logs() {
    // `WorkerGuard` drop flushes on exit; prompt stderr sync for non-GUI paths.
    #[cfg(not(windows))]
    {
        use std::io::Write;
        let _ = std::io::stderr().flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn crash_file_contains_required_fields() {
        let dir = tempdir().unwrap();
        let paths = WheeltermPaths::with_root(dir.path().to_path_buf());
        let path = write_crash_report(
            &paths,
            &CrashReport {
                thread: String::from("main"),
                payload: String::from("boom"),
                location: String::from("main.rs:1:1"),
                backtrace: String::from("..."),
            },
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("crash-"));
        assert!(text.contains("version:"));
        assert!(text.contains("target:"));
        assert!(text.contains("panic: boom"));
        assert!(text.contains("backtrace:"));
    }

    #[test]
    fn sanitize_redacts_credential_panic_text() {
        assert!(sanitize_panic_text("bad password: hunter2").contains("redacted"));
    }

    #[test]
    fn error_chain_format_includes_nested_causes() {
        let root: AnyhowError = anyhow::anyhow!("HRESULT 0x887A0001");
        let err = root
            .context("CreatePixelShader failed")
            .context("Creating DirectX render pipelines")
            .context("Creating DirectX renderer");
        let formatted = format_error_chain(&err);
        assert!(formatted.contains("Creating DirectX renderer"));
        assert!(formatted.contains("Creating DirectX render pipelines"));
        assert!(formatted.contains("CreatePixelShader failed"));
        assert!(formatted.contains("HRESULT 0x887A0001"));
    }
}
