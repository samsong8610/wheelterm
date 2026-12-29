//! Headless connect flow using [`ProviderRegistry`] (Serial + Local Shell).

use std::sync::Arc;

use wheelterm_core::{
    ConnectionProvider, CoreResult, Profile, ProviderRegistry, TerminalSession, TransportConfig,
    TransportKind,
};
use wheelterm_transport_local::LocalShellProvider;
use wheelterm_transport_serial::SerialProvider;

pub fn registry_with_transports() -> ProviderRegistry {
    let mut registry = ProviderRegistry::new();
    registry
        .register(Arc::new(SerialProvider::new()))
        .expect("serial");
    registry
        .register(Arc::new(LocalShellProvider::new()))
        .expect("local");
    registry
}

pub async fn connect_and_open_terminal(
    registry: &ProviderRegistry,
    profile: &Profile,
) -> CoreResult<Box<dyn TerminalSession>> {
    let kind = profile.transport_kind();
    let provider = registry.get(kind)?;
    let handle = provider.connect(profile).await?;
    provider.open_terminal(&handle).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::{LocalShellTransportConfig, SerialTransportConfig};

    #[tokio::test]
    async fn serial_connect_validates_port() {
        let registry = registry_with_transports();
        let profile = Profile::new(
            "s",
            TransportConfig::Serial(SerialTransportConfig::default()),
        );
        let err = connect_and_open_terminal(&registry, &profile).await;
        assert!(err.is_err());
    }

    #[tokio::test]
    async fn local_shell_connect_and_kill() {
        let registry = registry_with_transports();
        let profile = Profile::new(
            "local",
            TransportConfig::LocalShell(LocalShellTransportConfig {
                shell: Some("/bin/sh".into()),
                ..Default::default()
            }),
        );
        let session = connect_and_open_terminal(&registry, &profile)
            .await
            .expect("session");
        assert_eq!(session.handle().profile_id, profile.id);
        session.kill().await.expect("kill");
    }

    #[test]
    fn registry_has_serial_and_local() {
        let registry = registry_with_transports();
        assert!(registry.get(TransportKind::Serial).is_ok());
        assert!(registry.get(TransportKind::LocalShell).is_ok());
    }
}
