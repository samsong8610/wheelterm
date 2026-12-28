//! SSH transport (russh + fast-socks5 + ssh2-config) — Phase 0+ implementation.

mod config_import;
mod connection;
mod session;
mod tunnel;

use async_trait::async_trait;
use thiserror::Error;

use wheelterm_core::{
    ConnectionProvider, CoreError, CoreResult, Profile, SessionHandle, TerminalSession,
    TransportKind,
};

pub use config_import::SshConfigImporter;
pub use connection::SshConnection;
pub use session::SshTerminalSession;
pub use tunnel::TunnelManager;

#[derive(Debug, Error)]
pub enum SshTransportError {
    #[error("not implemented: {0}")]
    NotImplemented(String),
}

pub struct SshProvider;

impl Default for SshProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SshProvider {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl ConnectionProvider for SshProvider {
    fn kind(&self) -> TransportKind {
        TransportKind::Ssh
    }

    fn display_name(&self) -> &'static str {
        "SSH"
    }

    async fn connect(&self, profile: &Profile) -> CoreResult<SessionHandle> {
        let _conn = SshConnection::from_profile(profile)?;
        Ok(SessionHandle {
            id: uuid::Uuid::new_v4(),
            profile_id: profile.id,
        })
    }

    async fn open_terminal(&self, session: &SessionHandle) -> CoreResult<Box<dyn TerminalSession>> {
        Ok(Box::new(SshTerminalSession::stub(session.clone())))
    }
}

impl SshProvider {
    pub fn validate_profile(profile: &Profile) -> CoreResult<()> {
        match &profile.transport {
            wheelterm_core::TransportConfig::Ssh(_) => Ok(()),
            other => Err(CoreError::InvalidProfile(format!(
                "expected SSH transport, got {:?}",
                other.kind()
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::{Profile, SshTransportConfig, TransportConfig};

    #[tokio::test]
    async fn ssh_provider_connect_stub() {
        let provider = SshProvider::new();
        assert_eq!(provider.kind(), TransportKind::Ssh);
        let profile = Profile::new(
            "test",
            TransportConfig::Ssh(SshTransportConfig {
                host: "127.0.0.1".into(),
                port: 22,
                username: "root".into(),
                ..Default::default()
            }),
        );
        SshProvider::validate_profile(&profile).unwrap();
        let handle = provider.connect(&profile).await.unwrap();
        assert_eq!(handle.profile_id, profile.id);
        let term = provider.open_terminal(&handle).await.unwrap();
        assert_eq!(term.handle().id, handle.id);
    }
}
