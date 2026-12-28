use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreResult;
use crate::profile::Profile;

pub type SessionId = Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionHandle {
    pub id: SessionId,
    pub profile_id: Uuid,
}

/// Interactive terminal session (decoupled from transport).
#[async_trait]
pub trait TerminalSession: Send + Sync {
    fn handle(&self) -> &SessionHandle;

    async fn write(&self, data: &[u8]) -> CoreResult<()>;
    async fn resize(&self, cols: u16, rows: u16) -> CoreResult<()>;
    async fn kill(&self) -> CoreResult<()>;
}

/// Middleware hook (OSC scripts, logging, paste guard) applied around sessions.
#[async_trait]
pub trait SessionMiddleware: Send + Sync {
    async fn on_session_start(&self, profile: &Profile) -> CoreResult<()>;
    async fn on_bytes_from_peer(&self, data: &mut Vec<u8>) -> CoreResult<()>;
    async fn on_bytes_to_peer(&self, data: &mut Vec<u8>) -> CoreResult<()>;
}
