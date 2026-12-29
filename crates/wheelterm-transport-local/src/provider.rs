//! [`LocalShellProvider`].

use std::sync::Arc;

use async_trait::async_trait;
use dashmap::DashMap;

use wheelterm_core::{
    ConnectionProvider, CoreError, CoreResult, LocalShellTransportConfig, Profile, SessionHandle,
    TerminalSession, TransportConfig, TransportKind,
};

use crate::session::LocalShellSession;

#[derive(Clone, Default)]
pub struct LocalShellProvider {
    sessions: Arc<DashMap<uuid::Uuid, LocalSessionEntry>>,
}

#[derive(Clone)]
struct LocalSessionEntry {
    profile_id: uuid::Uuid,
    config: LocalShellTransportConfig,
    terminal: Option<Arc<LocalShellSession>>,
}

impl LocalShellProvider {
    pub fn new() -> Self {
        Self::default()
    }

    fn config_from_profile(profile: &Profile) -> CoreResult<LocalShellTransportConfig> {
        match &profile.transport {
            TransportConfig::LocalShell(cfg) => Ok(cfg.clone()),
            other => Err(CoreError::InvalidProfile(format!(
                "expected local_shell, got {:?}",
                other.kind()
            ))),
        }
    }
}

#[async_trait]
impl ConnectionProvider for LocalShellProvider {
    fn kind(&self) -> TransportKind {
        TransportKind::LocalShell
    }

    fn display_name(&self) -> &'static str {
        "Local Shell"
    }

    async fn connect(&self, profile: &Profile) -> CoreResult<SessionHandle> {
        let config = Self::config_from_profile(profile)?;
        let handle = SessionHandle {
            id: uuid::Uuid::new_v4(),
            profile_id: profile.id,
        };
        self.sessions.insert(
            handle.id,
            LocalSessionEntry {
                profile_id: profile.id,
                config,
                terminal: None,
            },
        );
        Ok(handle)
    }

    async fn open_terminal(&self, session: &SessionHandle) -> CoreResult<Box<dyn TerminalSession>> {
        let mut entry = self
            .sessions
            .get_mut(&session.id)
            .ok_or_else(|| CoreError::Transport("unknown local session".into()))?;
        if entry.profile_id != session.profile_id {
            return Err(CoreError::Transport("session profile mismatch".into()));
        }
        if let Some(term) = &entry.terminal {
            return Ok(Box::new(LocalShellSessionClone(term.clone())));
        }
        let term = LocalShellSession::spawn(session.clone(), entry.config.clone())?;
        let arc = Arc::new(term);
        entry.terminal = Some(arc.clone());
        Ok(Box::new(LocalShellSessionClone(arc)))
    }
}

struct LocalShellSessionClone(Arc<LocalShellSession>);

#[async_trait]
impl TerminalSession for LocalShellSessionClone {
    fn handle(&self) -> &SessionHandle {
        self.0.inner_handle()
    }

    async fn write(&self, data: &[u8]) -> CoreResult<()> {
        TerminalSession::write(self.0.as_ref(), data).await
    }

    async fn resize(&self, cols: u16, rows: u16) -> CoreResult<()> {
        TerminalSession::resize(self.0.as_ref(), cols, rows).await
    }

    async fn kill(&self) -> CoreResult<()> {
        TerminalSession::kill(self.0.as_ref()).await
    }
}
