//! [`SerialProvider`] — `ConnectionProvider` for serial ports.

use std::sync::Arc;

use async_trait::async_trait;
use dashmap::DashMap;

use wheelterm_core::{
    ConnectionProvider, CoreError, CoreResult, Profile, SerialTransportConfig, SessionHandle,
    TerminalSession, TransportConfig, TransportKind,
};

use crate::session::SerialTerminalSession;
use crate::settings::validate_serial_config;

#[derive(Clone, Default)]
pub struct SerialProvider {
    sessions: Arc<DashMap<uuid::Uuid, SerialSessionEntry>>,
}

#[derive(Clone)]
struct SerialSessionEntry {
    profile_id: uuid::Uuid,
    config: SerialTransportConfig,
    terminal: Option<Arc<SerialTerminalSession>>,
}

impl SerialProvider {
    pub fn new() -> Self {
        Self::default()
    }

    fn config_from_profile(profile: &Profile) -> CoreResult<SerialTransportConfig> {
        match &profile.transport {
            TransportConfig::Serial(cfg) => Ok(cfg.clone()),
            other => Err(CoreError::InvalidProfile(format!(
                "expected serial, got {:?}",
                other.kind()
            ))),
        }
    }
}

#[async_trait]
impl ConnectionProvider for SerialProvider {
    fn kind(&self) -> TransportKind {
        TransportKind::Serial
    }

    fn display_name(&self) -> &'static str {
        "Serial"
    }

    async fn connect(&self, profile: &Profile) -> CoreResult<SessionHandle> {
        let config = Self::config_from_profile(profile)?;
        validate_serial_config(&config).map_err(|e| CoreError::InvalidProfile(e.to_string()))?;
        let handle = SessionHandle {
            id: uuid::Uuid::new_v4(),
            profile_id: profile.id,
        };
        self.sessions.insert(
            handle.id,
            SerialSessionEntry {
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
            .ok_or_else(|| CoreError::Transport("unknown serial session".into()))?;
        if entry.profile_id != session.profile_id {
            return Err(CoreError::Transport("session profile mismatch".into()));
        }
        if let Some(term) = &entry.terminal {
            return Ok(Box::new(SerialTerminalSessionClone(term.clone())));
        }
        let term = SerialTerminalSession::open(session.clone(), entry.config.clone()).await?;
        let arc = Arc::new(term);
        entry.terminal = Some(arc.clone());
        Ok(Box::new(SerialTerminalSessionClone(arc)))
    }
}

struct SerialTerminalSessionClone(Arc<SerialTerminalSession>);

#[async_trait]
impl TerminalSession for SerialTerminalSessionClone {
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

#[cfg(test)]
mod tests {
    use wheelterm_core::{Profile, SerialTransportConfig, TransportConfig, TransportKind};

    use super::*;

    #[tokio::test]
    async fn serial_provider_connect_registers_handle() {
        let provider = SerialProvider::new();
        assert_eq!(provider.kind(), TransportKind::Serial);
        let profile = Profile::new(
            "serial",
            TransportConfig::Serial(SerialTransportConfig {
                port_name: "COM1".into(),
                baud_rate: 115_200,
                ..Default::default()
            }),
        );
        let handle = provider.connect(&profile).await.unwrap();
        assert_eq!(handle.profile_id, profile.id);
    }
}
