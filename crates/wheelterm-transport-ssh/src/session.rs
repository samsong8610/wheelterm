//! SSH shell channel as [`TerminalSession`].

use async_trait::async_trait;

use wheelterm_core::{CoreResult, SessionHandle, TerminalSession};

#[derive(Debug, Clone)]
pub struct SshTerminalSession {
    handle: SessionHandle,
}

impl SshTerminalSession {
    pub fn stub(handle: SessionHandle) -> Self {
        Self { handle }
    }
}

#[async_trait]
impl TerminalSession for SshTerminalSession {
    fn handle(&self) -> &SessionHandle {
        &self.handle
    }

    async fn write(&self, _data: &[u8]) -> CoreResult<()> {
        Ok(())
    }

    async fn resize(&self, _cols: u16, _rows: u16) -> CoreResult<()> {
        Ok(())
    }

    async fn kill(&self) -> CoreResult<()> {
        Ok(())
    }
}
