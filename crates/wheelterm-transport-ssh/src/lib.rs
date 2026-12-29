//! SSH transport (russh + fast-socks5 + ssh2-config) — Phase 0+ implementation.

mod config_import;
mod connection;
mod handler;
pub mod host_key;
mod session;
mod tunnel;

use std::sync::Arc;

use async_trait::async_trait;
use dashmap::DashMap;
use thiserror::Error;

use wheelterm_core::{
    ConnectionProvider, CoreError, CoreResult, Profile, SessionHandle, TerminalSession,
    TransportKind, TunnelCapable, TunnelRule, TunnelSnapshot,
};

pub use config_import::SshConfigImporter;
pub use connection::{SshConnection, SshShellSession};
pub use host_key::{
    fingerprint_sha256, HostKeyVerifier, KnownHostVerdict, KnownHostsPolicy, KnownHostsStore,
    StrictHostKeyVerifier, TrustUnknownHostVerifier,
};
pub use session::SshTerminalSession;
pub use tunnel::TunnelManager;

#[derive(Debug, Error)]
pub enum SshTransportError {
    #[error("not implemented: {0}")]
    NotImplemented(String),
}

#[derive(Clone, Default)]
pub struct SshProvider {
    inner: Arc<SshProviderInner>,
}

struct SshProviderInner {
    connections: DashMap<uuid::Uuid, Arc<SshConnection>>,
    verifier: Arc<dyn HostKeyVerifier>,
}

impl Default for SshProviderInner {
    fn default() -> Self {
        Self {
            connections: DashMap::new(),
            verifier: Arc::new(StrictHostKeyVerifier),
        }
    }
}

impl SshProvider {
    pub fn new() -> Self {
        Self::with_verifier(Arc::new(StrictHostKeyVerifier))
    }

    pub fn with_verifier(verifier: Arc<dyn HostKeyVerifier>) -> Self {
        Self {
            inner: Arc::new(SshProviderInner {
                connections: DashMap::new(),
                verifier,
            }),
        }
    }

    pub fn with_trust_unknown_hosts() -> Self {
        Self::with_verifier(Arc::new(TrustUnknownHostVerifier))
    }

    fn policy(&self) -> KnownHostsPolicy {
        KnownHostsPolicy::with_default_path(self.inner.verifier.clone())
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
        SshProvider::validate_profile(profile)?;
        let conn = SshConnection::connect(profile, self.policy()).await?;
        let handle = SessionHandle {
            id: uuid::Uuid::new_v4(),
            profile_id: profile.id,
        };
        self.inner.connections.insert(handle.id, Arc::new(conn));
        Ok(handle)
    }

    async fn open_terminal(&self, session: &SessionHandle) -> CoreResult<Box<dyn TerminalSession>> {
        let conn = self
            .inner
            .connections
            .get(&session.id)
            .ok_or_else(|| CoreError::Transport("unknown SSH session handle".into()))?;
        let shell = conn.open_shell(80, 24).await?;
        Ok(Box::new(SshTerminalSession::new(session.clone(), shell)))
    }
}

#[async_trait]
impl TunnelCapable for SshProvider {
    async fn open_tunnel(&self, session: &SessionHandle, rule: TunnelRule) -> CoreResult<()> {
        let conn = self
            .inner
            .connections
            .get(&session.id)
            .ok_or_else(|| CoreError::Transport("unknown SSH session".into()))?;
        conn.open_tunnel(rule).await
    }

    async fn close_tunnel(&self, session: &SessionHandle, rule: &TunnelRule) -> CoreResult<()> {
        let conn = self
            .inner
            .connections
            .get(&session.id)
            .ok_or_else(|| CoreError::Transport("unknown SSH session".into()))?;
        conn.close_tunnel(rule).await
    }

    async fn list_tunnels(&self, session: &SessionHandle) -> CoreResult<Vec<TunnelSnapshot>> {
        let conn = self
            .inner
            .connections
            .get(&session.id)
            .ok_or_else(|| CoreError::Transport("unknown SSH session".into()))?;
        Ok(conn.list_tunnels().await)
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

    pub fn connection(&self, id: uuid::Uuid) -> Option<Arc<SshConnection>> {
        self.inner.connections.get(&id).map(|e| e.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::{Profile, SshTransportConfig, TransportConfig};

    #[tokio::test]
    async fn ssh_provider_validate_profile() {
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
    }
}

#[cfg(test)]
mod integration;
