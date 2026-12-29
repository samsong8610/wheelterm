//! SFTP subsystem on an existing [`SshConnection`] SSH session.

use std::path::Path;
use std::sync::Arc;

use russh_sftp::client::SftpSession;
use russh_sftp::protocol::FileAttributes;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Mutex;
use wheelterm_core::{
    CoreError, CoreResult, RemoteDirEntry, TransferCancellation, TransferProgress,
};

use crate::connection::SshConnection;

const CHUNK: usize = 32 * 1024;

pub struct SftpController {
    connection: Arc<SshConnection>,
    session: Mutex<Option<Arc<SftpSession>>>,
}

impl SftpController {
    pub fn new(connection: Arc<SshConnection>) -> Self {
        Self {
            connection,
            session: Mutex::new(None),
        }
    }

    async fn session(&self) -> CoreResult<Arc<SftpSession>> {
        let mut guard = self.session.lock().await;
        if let Some(existing) = guard.as_ref() {
            return Ok(existing.clone());
        }
        let channel = self
            .connection
            .handle
            .lock()
            .await
            .channel_open_session()
            .await
            .map_err(|e| CoreError::Transport(format!("sftp channel: {e}")))?;
        channel
            .request_subsystem(true, "sftp")
            .await
            .map_err(|e| CoreError::Transport(format!("sftp subsystem: {e}")))?;
        let sftp = SftpSession::new(channel.into_stream())
            .await
            .map_err(|e| CoreError::Transport(format!("sftp init: {e}")))?;
        let arc = Arc::new(sftp);
        *guard = Some(arc.clone());
        Ok(arc)
    }

    pub async fn list_remote_dir(&self, path: &str) -> CoreResult<Vec<RemoteDirEntry>> {
        let sftp = self.session().await?;
        let canonical = if path.is_empty() || path == "." {
            sftp.canonicalize(".").await.map_err(map_sftp_err)?
        } else {
            path.to_string()
        };
        let dir = sftp.read_dir(&canonical).await.map_err(map_sftp_err)?;
        let mut out = Vec::new();
        for entry in dir {
            let name = entry.file_name();
            let child_path = entry.path();
            let meta = entry.metadata();
            out.push(entry_from_meta(name, child_path, &meta));
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    pub async fn mkdir(&self, remote_path: &str) -> CoreResult<()> {
        let sftp = self.session().await?;
        sftp.create_dir(remote_path).await.map_err(map_sftp_err)
    }

    pub async fn rename(&self, from: &str, to: &str) -> CoreResult<()> {
        let sftp = self.session().await?;
        sftp.rename(from, to).await.map_err(map_sftp_err)
    }

    pub async fn remove(&self, remote_path: &str) -> CoreResult<()> {
        let sftp = self.session().await?;
        let meta = sftp.metadata(remote_path).await.map_err(map_sftp_err)?;
        if meta.file_type().is_dir() {
            sftp.remove_dir(remote_path).await.map_err(map_sftp_err)
        } else {
            sftp.remove_file(remote_path).await.map_err(map_sftp_err)
        }
    }

    pub async fn download_file(
        &self,
        remote_path: &str,
        local_path: &Path,
        on_progress: Option<&(dyn Fn(TransferProgress) + Send + Sync)>,
        cancel: &TransferCancellation,
    ) -> CoreResult<()> {
        let sftp = self.session().await?;
        let meta = sftp.metadata(remote_path).await.map_err(map_sftp_err)?;
        if meta.file_type().is_dir() {
            return Err(CoreError::Transport("cannot download a directory".into()));
        }
        let total = Some(meta.size.unwrap_or(0));
        let mut remote = sftp.open(remote_path).await.map_err(map_sftp_err)?;
        let mut local = File::create(local_path)
            .await
            .map_err(|e| CoreError::Transport(format!("create local file: {e}")))?;
        let mut transferred = 0u64;
        report_progress(on_progress, transferred, total);
        let mut buf = vec![0u8; CHUNK];
        loop {
            if cancel.is_cancelled() {
                let _ = tokio::fs::remove_file(local_path).await;
                return Err(CoreError::Transport("transfer cancelled".into()));
            }
            let n = remote
                .read(&mut buf)
                .await
                .map_err(|e| CoreError::Transport(format!("sftp read: {e}")))?;
            if n == 0 {
                break;
            }
            local
                .write_all(&buf[..n])
                .await
                .map_err(|e| CoreError::Transport(format!("write local: {e}")))?;
            transferred += n as u64;
            report_progress(on_progress, transferred, total);
        }
        local.flush().await.ok();
        Ok(())
    }

    pub async fn upload_file(
        &self,
        local_path: &Path,
        remote_path: &str,
        on_progress: Option<&(dyn Fn(TransferProgress) + Send + Sync)>,
        cancel: &TransferCancellation,
    ) -> CoreResult<()> {
        let metadata = tokio::fs::metadata(local_path)
            .await
            .map_err(|e| CoreError::Transport(format!("local metadata: {e}")))?;
        let total = Some(metadata.len());
        let mut local = File::open(local_path)
            .await
            .map_err(|e| CoreError::Transport(format!("open local: {e}")))?;
        let sftp = self.session().await?;
        let mut remote = sftp.create(remote_path).await.map_err(map_sftp_err)?;
        let mut transferred = 0u64;
        report_progress(on_progress, transferred, total);
        let mut buf = vec![0u8; CHUNK];
        loop {
            if cancel.is_cancelled() {
                let _ = sftp.remove_file(remote_path).await;
                return Err(CoreError::Transport("transfer cancelled".into()));
            }
            let n = local
                .read(&mut buf)
                .await
                .map_err(|e| CoreError::Transport(format!("read local: {e}")))?;
            if n == 0 {
                break;
            }
            remote
                .write_all(&buf[..n])
                .await
                .map_err(|e| CoreError::Transport(format!("sftp write: {e}")))?;
            transferred += n as u64;
            report_progress(on_progress, transferred, total);
        }
        let _ = remote.flush().await;
        Ok(())
    }
}

fn report_progress(
    on_progress: Option<&(dyn Fn(TransferProgress) + Send + Sync)>,
    transferred: u64,
    total: Option<u64>,
) {
    if let Some(cb) = on_progress {
        cb(TransferProgress {
            transferred_bytes: transferred,
            total_bytes: total,
        });
    }
}

fn entry_from_meta(name: String, path: String, attrs: &FileAttributes) -> RemoteDirEntry {
    let ft = attrs.file_type();
    let is_dir = ft.is_dir();
    let is_symlink = ft.is_symlink();
    let size = attrs.size.unwrap_or(0);
    let permissions_display = format_mode(attrs.permissions);
    let modified_unix = attrs.mtime.map(|ts| ts as u64);
    RemoteDirEntry {
        name,
        path,
        size,
        is_dir,
        is_symlink,
        permissions_display,
        modified_unix,
    }
}

fn format_mode(perms: Option<u32>) -> String {
    let Some(mode) = perms else {
        return "?????????".into();
    };
    let mut s = String::with_capacity(10);
    s.push(if (mode & 0o040000) != 0 {
        'd'
    } else if (mode & 0o120000) != 0 {
        'l'
    } else {
        '-'
    });
    for shift in [6, 3, 0] {
        let triplet = (mode >> shift) & 0o7;
        s.push(if triplet & 4 != 0 { 'r' } else { '-' });
        s.push(if triplet & 2 != 0 { 'w' } else { '-' });
        s.push(if triplet & 1 != 0 { 'x' } else { '-' });
    }
    s
}

fn map_sftp_err(err: russh_sftp::client::error::Error) -> CoreError {
    CoreError::Transport(format!("sftp: {err}"))
}
