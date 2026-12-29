//! Remote file transfer types (SFTP and future transports).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// One row in a remote directory listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteDirEntry {
    pub name: String,
    /// Full remote path including trailing slash for directories when canonical.
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub is_symlink: bool,
    /// Human-readable permission/type summary (e.g. `drwxr-xr-x` or `‑rw‑r‑‑r‑‑`).
    pub permissions_display: String,
    /// Unix seconds since epoch when available.
    pub modified_unix: Option<u64>,
}

/// Incremental progress for upload/download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransferProgress {
    pub transferred_bytes: u64,
    /// Total size when known up-front.
    pub total_bytes: Option<u64>,
}

/// Cooperative cancel token shared between UI and transport.
#[derive(Debug, Clone, Default)]
pub struct TransferCancellation {
    flag: Arc<AtomicBool>,
}

impl TransferCancellation {
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }

    pub fn reset(&self) {
        self.flag.store(false, Ordering::Release);
    }
}
