//! WheelTerm application entry — Phase 0 headless bootstrap; enable `gui` for gpui-kit spike.

#![cfg_attr(
    all(not(debug_assertions), feature = "gui"),
    windows_subsystem = "windows"
)]

mod cli;
mod crash;
mod doctor;
mod logging;
mod operability;
mod vm;

#[cfg(feature = "gui")]
mod gui;

use std::sync::Arc;

use anyhow::Result;
use tracing::info;
use wheelterm_core::{purge_stale_logs, ProviderRegistry, WheeltermPaths};
use wheelterm_transport_local::LocalShellProvider;
use wheelterm_transport_serial::SerialProvider;
use wheelterm_transport_ssh::SshProvider;

use crate::cli::{parse_cli_from_env, print_version, resolve_log_level};
use crate::crash::install_panic_hook;
#[cfg(feature = "gui")]
use crate::crash::{flush_logs, report_fatal_startup_error};
use crate::logging::{console_logging_enabled, init_logging};
use crate::operability::diagnostics::export_diagnostics_bundle;

fn build_registry() -> ProviderRegistry {
    let mut registry = ProviderRegistry::new();
    registry
        .register(Arc::new(SshProvider::new()))
        .expect("register ssh");
    registry
        .register(Arc::new(SerialProvider::new()))
        .expect("register serial");
    registry
        .register(Arc::new(LocalShellProvider::new()))
        .expect("register local shell");
    registry
}

fn main() -> Result<()> {
    let cli = parse_cli_from_env();
    if cli.show_version {
        print_version();
        return Ok(());
    }

    let paths = WheeltermPaths::resolve()?;
    if cli.show_log_dir {
        println!("{}", paths.logs_app_dir().display());
        return Ok(());
    }

    install_panic_hook(paths.clone());

    let level = resolve_log_level(&cli);
    let console = console_logging_enabled(cli.console_log);
    let _log_guard = init_logging(&paths, &level, console);

    if paths.windows_readonly_exe_fallback {
        tracing::warn!(
            root = %paths.root.display(),
            "executable directory is not writable; using LocalAppData fallback for WheelTerm data"
        );
    }

    if cli.run_doctor {
        println!("{}", doctor::run_doctor(&paths));
        return Ok(());
    }

    if cli.export_diagnostics {
        let zip = export_diagnostics_bundle(&paths)?;
        println!("{}", zip.display());
        return Ok(());
    }

    if let Err(err) = purge_stale_logs(&paths) {
        tracing::warn!(error = %err, "failed to purge stale log files");
    }
    let _ = std::fs::create_dir_all(paths.logs_sessions_dir());

    let registry = build_registry();
    let kinds: Vec<_> = registry.kinds().collect();
    info!(?kinds, "WheelTerm providers registered");

    #[cfg(feature = "gui")]
    {
        info!("starting GUI on main thread (gpui application loop)");
        if let Err(err) = gui::run(&paths) {
            report_fatal_startup_error(
                "WheelTerm could not start the graphical interface.",
                &paths,
                Some(&err.to_string()),
            );
            flush_logs();
            std::process::exit(1);
        }
        return Ok(());
    }

    #[cfg(not(feature = "gui"))]
    {
        info!("running headless bootstrap (default); build with --features gui for UI spike");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::TransportKind;

    #[test]
    fn registry_has_ssh_and_serial() {
        let registry = build_registry();
        assert!(registry.get(TransportKind::Ssh).is_ok());
        assert!(registry.get(TransportKind::Serial).is_ok());
        assert!(registry.get(TransportKind::LocalShell).is_ok());
    }
}
