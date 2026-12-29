//! WheelTerm application entry — Phase 0 headless bootstrap; enable `gui` for gpui-kit spike.

#![cfg_attr(
    all(not(debug_assertions), feature = "gui"),
    windows_subsystem = "windows"
)]

mod vm;

#[cfg(feature = "gui")]
mod gui;

use std::sync::Arc;

use anyhow::Result;
use tracing::info;
use wheelterm_core::ProviderRegistry;
use wheelterm_transport_local::LocalShellProvider;
use wheelterm_transport_serial::SerialProvider;
use wheelterm_transport_ssh::SshProvider;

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

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

fn main() -> Result<()> {
    init_tracing();

    let registry = build_registry();
    let kinds: Vec<_> = registry.kinds().collect();
    info!(?kinds, "WheelTerm providers registered");

    #[cfg(feature = "gui")]
    {
        info!("starting GUI on main thread (gpui application loop)");
        gui::run();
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
