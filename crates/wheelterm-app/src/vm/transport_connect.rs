//! Headless connect flow using [`ProviderRegistry`] (Serial + Local Shell).

use std::sync::Arc;

use wheelterm_core::SessionHandle;
use wheelterm_core::{
    ConnectionProvider, CoreResult, Profile, ProviderRegistry, TerminalSession, TransportConfig,
    TransportKind,
};
use wheelterm_transport_local::{LocalShellProvider, LocalShellSession};
use wheelterm_transport_serial::{SerialProvider, SerialTerminalSession};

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

/// Ephemeral local shell used for **Ctrl+T** / toolbar quick-open (not persisted).
pub fn quick_local_shell_profile() -> Profile {
    use wheelterm_core::{LocalShellTransportConfig, TransportConfig};
    Profile::new(
        "Local Shell",
        TransportConfig::LocalShell(LocalShellTransportConfig::default()),
    )
}

pub async fn spawn_local_shell_session(profile: &Profile) -> CoreResult<LocalShellSession> {
    let TransportConfig::LocalShell(cfg) = &profile.transport else {
        return Err(wheelterm_core::CoreError::InvalidProfile(
            "not local shell".into(),
        ));
    };
    let handle = SessionHandle {
        id: uuid::Uuid::new_v4(),
        profile_id: profile.id,
    };
    LocalShellSession::spawn(handle, cfg.clone())
}

pub async fn spawn_serial_session(profile: &Profile) -> CoreResult<SerialTerminalSession> {
    let TransportConfig::Serial(cfg) = &profile.transport else {
        return Err(wheelterm_core::CoreError::InvalidProfile(
            "not serial".into(),
        ));
    };
    let handle = SessionHandle {
        id: uuid::Uuid::new_v4(),
        profile_id: profile.id,
    };
    SerialTerminalSession::open(handle, cfg.clone()).await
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
            TransportConfig::LocalShell(LocalShellTransportConfig::default()),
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

    #[test]
    fn quick_local_shell_profile_is_ephemeral_local_transport() {
        let profile = quick_local_shell_profile();
        assert_eq!(profile.name, "Local Shell");
        assert!(matches!(profile.transport, TransportConfig::LocalShell(_)));
    }
}
