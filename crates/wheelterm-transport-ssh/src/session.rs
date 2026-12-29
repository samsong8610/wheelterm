//! SSH shell channel as [`TerminalSession`].

use async_trait::async_trait;
use tokio::sync::mpsc;

use wheelterm_core::{CoreResult, SessionHandle, TerminalSession};

use crate::connection::SshShellSession;

#[derive(Debug)]
pub struct SshTerminalSession {
    handle: SessionHandle,
    shell: SshShellSession,
}

impl SshTerminalSession {
    pub fn new(handle: SessionHandle, shell: SshShellSession) -> Self {
        Self { handle, shell }
    }

    pub fn output_receiver(&mut self) -> &mut mpsc::Receiver<Vec<u8>> {
        &mut self.shell.output_rx
    }
}

#[async_trait]
impl TerminalSession for SshTerminalSession {
    fn handle(&self) -> &SessionHandle {
        &self.handle
    }

    async fn write(&self, data: &[u8]) -> CoreResult<()> {
        self.shell.write(data).await
    }

    async fn resize(&self, cols: u16, rows: u16) -> CoreResult<()> {
        self.shell.resize(cols, rows).await
    }

    async fn kill(&self) -> CoreResult<()> {
        Ok(())
    }
}
