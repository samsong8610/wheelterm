//! Lightweight CLI flag parsing for `main()` (no clap dependency).

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CliOptions {
    pub show_version: bool,
    pub show_log_dir: bool,
    pub run_doctor: bool,
    pub log_level: Option<String>,
    pub console_log: bool,
    pub export_diagnostics: bool,
}

const LOG_LEVELS: &[&str] = &["trace", "debug", "info", "warn", "error"];

pub fn parse_cli_from_env() -> CliOptions {
    parse_cli_args(std::env::args_os())
}

pub fn parse_cli_args<I>(args: I) -> CliOptions
where
    I: IntoIterator<Item = std::ffi::OsString>,
{
    let args: Vec<_> = args.into_iter().collect();
    let mut opts = CliOptions::default();
    let mut i = 1usize;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        match s.as_ref() {
            "--version" | "-V" => opts.show_version = true,
            "--log-dir" => opts.show_log_dir = true,
            "--doctor" => opts.run_doctor = true,
            "--console-log" => opts.console_log = true,
            "--export-diagnostics" => opts.export_diagnostics = true,
            "--log-level" => {
                if let Some(next) = args.get(i + 1) {
                    opts.log_level = Some(next.to_string_lossy().into_owned());
                    i += 1;
                }
            }
            other if let Some(level) = other.strip_prefix("--log-level=") => {
                opts.log_level = Some(level.to_string());
            }
            _ => {}
        }
        i += 1;
    }
    opts
}

pub fn resolve_log_level(cli: &CliOptions) -> String {
    if let Some(level) = &cli.log_level {
        let lower = level.to_ascii_lowercase();
        if LOG_LEVELS.contains(&lower.as_str()) {
            return lower;
        }
    }
    if let Ok(level) = std::env::var("WHEELTERM_LOG") {
        if !level.is_empty() {
            return level;
        }
    }
    if let Ok(level) = std::env::var("RUST_LOG") {
        if !level.is_empty() {
            return level;
        }
    }
    String::from("info")
}

pub fn version_report_lines() -> Vec<String> {
    let version = env!("CARGO_PKG_VERSION");
    let commit = option_env!("WHEELTERM_GIT_COMMIT").unwrap_or("unknown");
    let profile = option_env!("WHEELTERM_BUILD_PROFILE").unwrap_or("unknown");
    let target = option_env!("WHEELTERM_TARGET").unwrap_or("unknown");
    vec![
        format!("wheelterm {version}"),
        format!("commit: {commit}"),
        format!("target: {target}"),
        format!("profile: {profile}"),
    ]
}

pub fn version_report() -> String {
    version_report_lines().join("\n")
}

pub fn print_version() {
    for line in version_report_lines() {
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn parses_version_and_doctor_flags() {
        let args = vec![
            OsString::from("wheelterm"),
            OsString::from("--doctor"),
            OsString::from("-V"),
        ];
        let opts = parse_cli_args(args);
        assert!(opts.run_doctor);
        assert!(opts.show_version);
    }

    #[test]
    fn parses_log_level_equals_form() {
        let args = vec![
            OsString::from("wheelterm"),
            OsString::from("--log-level=debug"),
        ];
        let opts = parse_cli_args(args);
        assert_eq!(opts.log_level.as_deref(), Some("debug"));
    }

    #[test]
    fn resolve_log_level_prefers_cli() {
        let opts = CliOptions {
            log_level: Some(String::from("warn")),
            ..Default::default()
        };
        assert_eq!(resolve_log_level(&opts), "warn");
    }
}
