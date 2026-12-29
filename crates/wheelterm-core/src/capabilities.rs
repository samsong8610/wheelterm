use std::path::Path;

use async_trait::async_trait;

use crate::error::CoreResult;
use crate::file_transfer::{RemoteDirEntry, TransferCancellation, TransferProgress};
use crate::tunnel::{TunnelRule, TunnelSnapshot};
use crate::SessionHandle;

/// Optional capability: port forwarding / SOCKS dynamic proxy.
#[async_trait]
pub trait TunnelCapable: Send + Sync {
    async fn open_tunnel(&self, session: &SessionHandle, rule: TunnelRule) -> CoreResult<()>;
    async fn close_tunnel(&self, session: &SessionHandle, rule: &TunnelRule) -> CoreResult<()>;

    async fn list_tunnels(&self, session: &SessionHandle) -> CoreResult<Vec<TunnelSnapshot>>;
}

/// Optional capability: SFTP / file transfer (Phase 2+).
#[async_trait]
pub trait FileTransferCapable: Send + Sync {
    async fn list_remote_dir(
        &self,
        session: &SessionHandle,
        path: &str,
    ) -> CoreResult<Vec<RemoteDirEntry>>;

    async fn download_file(
        &self,
        session: &SessionHandle,
        remote_path: &str,
        local_path: &Path,
        on_progress: Option<&(dyn Fn(TransferProgress) + Send + Sync)>,
        cancel: &TransferCancellation,
    ) -> CoreResult<()>;

    async fn upload_file(
        &self,
        session: &SessionHandle,
        local_path: &Path,
        remote_path: &str,
        on_progress: Option<&(dyn Fn(TransferProgress) + Send + Sync)>,
        cancel: &TransferCancellation,
    ) -> CoreResult<()>;

    async fn mkdir(&self, session: &SessionHandle, remote_path: &str) -> CoreResult<()>;

    async fn rename(
        &self,
        session: &SessionHandle,
        from_remote: &str,
        to_remote: &str,
    ) -> CoreResult<()>;

    async fn remove(&self, session: &SessionHandle, remote_path: &str) -> CoreResult<()>;
}
