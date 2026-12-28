use async_trait::async_trait;

use crate::error::CoreResult;
use crate::profile::{Profile, TransportKind};
use crate::session::{SessionHandle, TerminalSession};

/// Opens connections for a given transport kind (SSH, Serial, Local Shell, …).
#[async_trait]
pub trait ConnectionProvider: Send + Sync {
    fn kind(&self) -> TransportKind;
    fn display_name(&self) -> &'static str;

    async fn connect(&self, profile: &Profile) -> CoreResult<SessionHandle>;
    async fn open_terminal(&self, session: &SessionHandle) -> CoreResult<Box<dyn TerminalSession>>;
}
