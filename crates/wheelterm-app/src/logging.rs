//! `tracing-subscriber` file + optional console logging.

#[cfg(test)]
use std::path::Path;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Registry};
use wheelterm_core::WheeltermPaths;

pub struct LogGuard {
    _worker: WorkerGuard,
}

pub fn init_logging(paths: &WheeltermPaths, level: &str, console: bool) -> LogGuard {
    let app_dir = paths.logs_app_dir();
    std::fs::create_dir_all(&app_dir).expect("create logs/app directory");

    let file_appender = tracing_appender::rolling::daily(&app_dir, "wheelterm");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let filter = EnvFilter::try_new(level).unwrap_or_else(|_| EnvFilter::new("info"));

    let fmt_file = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true);

    if console {
        let fmt_console = tracing_subscriber::fmt::layer().with_target(true);
        Registry::default()
            .with(filter)
            .with(fmt_file)
            .with(fmt_console)
            .init();
    } else {
        Registry::default().with(filter).with(fmt_file).init();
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

    use super::*;

    #[test]
    fn daily_log_naming_documents_pattern() {
        let hint = daily_log_naming_hint(Path::new("/tmp/logs/app"));
        assert!(hint.contains("wheelterm."));
        assert!(hint.contains("YYYY-MM-DD"));
    }
}
