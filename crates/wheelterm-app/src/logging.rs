//! `tracing-subscriber` file + optional console logging with runtime level reload.

#[cfg(test)]
use std::path::Path;
use std::sync::OnceLock;

use tracing::subscriber::set_global_default;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::filter::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::reload;
use tracing_subscriber::Registry;
use wheelterm_core::WheeltermPaths;

static LOG_RELOAD: OnceLock<reload::Handle<EnvFilter, Registry>> = OnceLock::new();

pub struct LogGuard {
    _worker: WorkerGuard,
}

/// Handle for changing the global tracing filter after [`init_logging`].
#[cfg_attr(not(any(test, feature = "gui")), allow(dead_code))]
pub fn log_level_handle() -> Option<&'static reload::Handle<EnvFilter, Registry>> {
    LOG_RELOAD.get()
}

pub fn normalize_log_level(level: &str) -> Option<&'static str> {
    match level.trim().to_ascii_lowercase().as_str() {
        "trace" => Some("trace"),
        "debug" => Some("debug"),
        "info" => Some("info"),
        "warn" => Some("warn"),
        "error" => Some("error"),
        _ => None,
    }
}

#[cfg_attr(not(any(test, feature = "gui")), allow(dead_code))]
pub fn set_global_log_level(level: &str) -> bool {
    let Some(level) = normalize_log_level(level) else {
        return false;
    };
    let Some(handle) = log_level_handle() else {
        return false;
    };
    let ok = handle
        .modify(|filter| *filter = EnvFilter::new(level))
        .is_ok();
    if ok {
        record_runtime_log_level(level);
    }
    ok
}

#[cfg_attr(not(any(test, feature = "gui")), allow(dead_code))]
pub fn current_global_log_level() -> String {
    std::env::var("WHEELTERM_RUNTIME_LOG_LEVEL").unwrap_or_else(|_| String::from("info"))
}

fn record_runtime_log_level(level: &str) {
    if let Some(level) = normalize_log_level(level) {
        // Best-effort mirror for health UI when EnvFilter was set at startup.
        std::env::set_var("WHEELTERM_RUNTIME_LOG_LEVEL", level);
    }
}

pub fn init_logging(paths: &WheeltermPaths, level: &str, console: bool) -> LogGuard {
    let app_dir = paths.logs_app_dir();
    std::fs::create_dir_all(&app_dir).expect("create logs/app directory");

    let file_appender = tracing_appender::rolling::daily(&app_dir, "wheelterm");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let initial = normalize_log_level(level).unwrap_or("info");
    record_runtime_log_level(initial);
    let (filter_layer, reload_handle) = reload::Layer::new(EnvFilter::new(initial));

    let fmt_file = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true);

    if console {
        let fmt_console = tracing_subscriber::fmt::layer().with_target(true);
        let subscriber = Registry::default()
            .with(filter_layer)
            .with(fmt_file)
            .with(fmt_console);
        let _ = set_global_default(subscriber);
        let _ = LOG_RELOAD.set(reload_handle);
    } else {
        let subscriber = Registry::default().with(filter_layer).with(fmt_file);
        let _ = set_global_default(subscriber);
        let _ = LOG_RELOAD.set(reload_handle);
    }

    LogGuard { _worker: guard }
}

pub fn console_logging_enabled(cli_console: bool) -> bool {
    cli_console
        || cfg!(debug_assertions)
        || !cfg!(feature = "gui")
        || std::env::var_os("WHEELTERM_LOG_CONSOLE").is_some()
}

/// Human-readable note for docs: daily files are named `wheelterm.YYYY-MM-DD`.
#[cfg(test)]
pub fn daily_log_naming_hint(app_dir: &Path) -> String {
    format!("{}", app_dir.join("wheelterm.YYYY-MM-DD.log").display())
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::MutexGuard;

    use super::*;

    /// Serialize tests that read or write the process-wide runtime log level.
    fn runtime_log_level_test_lock() -> MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn daily_log_naming_documents_pattern() {
        let hint = daily_log_naming_hint(Path::new("/tmp/logs/app"));
        assert!(hint.contains("wheelterm."));
        assert!(hint.contains("YYYY-MM-DD"));
    }

    #[test]
    fn normalize_rejects_garbage() {
        assert_eq!(normalize_log_level("DEBUG"), Some("debug"));
        assert!(normalize_log_level("verbose").is_none());
    }

    #[test]
    fn set_global_log_level_updates_runtime_env() {
        let _lock = runtime_log_level_test_lock();
        let dir = tempfile::tempdir().unwrap();
        let paths = WheeltermPaths::with_root(dir.path().to_path_buf());
        let _guard = init_logging(&paths, "info", false);
        assert!(set_global_log_level("debug"));
        assert_eq!(current_global_log_level(), "debug");
    }

    #[test]
    fn reload_handle_updates_filters() {
        let _lock = runtime_log_level_test_lock();
        let dir = tempfile::tempdir().unwrap();
        let paths = WheeltermPaths::with_root(dir.path().to_path_buf());
        let _guard = init_logging(&paths, "info", false);
        let handle = log_level_handle().expect("reload handle");
        assert!(handle.modify(|f| *f = EnvFilter::new("trace")).is_ok());
        record_runtime_log_level("trace");
        assert_eq!(current_global_log_level(), "trace");
    }
}
