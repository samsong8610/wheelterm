use async_trait::async_trait;

use crate::error::CoreResult;
use crate::tunnel::TunnelRule;
use crate::SessionHandle;

/// Optional capability: port forwarding / SOCKS dynamic proxy.
#[async_trait]
pub trait TunnelCapable: Send + Sync {
    async fn open_tunnel(&self, session: &SessionHandle, rule: TunnelRule) -> CoreResult<()>;
    async fn close_tunnel(&self, session: &SessionHandle, rule: &TunnelRule) -> CoreResult<()>;
}

/// Optional capability: SFTP / file transfer (Phase 2+).
#[async_trait]
pub trait FileTransferCapable: Send + Sync {
    async fn list_remote_dir(&self, session: &SessionHandle, path: &str)
        -> CoreResult<Vec<String>>;
}
