//! Session output logging middleware with privacy pause and optional ANSI stripping.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use async_trait::async_trait;
use std::time::{SystemTime, UNIX_EPOCH};

use wheelterm_terminal::strip_ansi_escapes;

use crate::error::CoreResult;
use crate::profile::Profile;
use crate::session::SessionMiddleware;

#[derive(Debug, Clone)]
pub struct SessionLoggerOptions {
    pub strip_ansi: bool,
    pub log_path: PathBuf,
}

#[derive(Debug)]
pub struct SessionLoggerMiddleware {
    options: SessionLoggerOptions,
    enabled: AtomicBool,
    privacy_pause: AtomicBool,
    file: Mutex<Option<File>>,
}

impl SessionLoggerMiddleware {
    pub fn new(options: SessionLoggerOptions) -> Self {
        Self {
            options,
            enabled: AtomicBool::new(false),
            privacy_pause: AtomicBool::new(false),
            file: Mutex::new(None),
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::SeqCst);
        if !on {
            let mut guard = self.file.lock().expect("logger file lock");
            *guard = None;
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    /// When true, bytes are not written to the log (e.g. password prompts).
    pub fn set_privacy_pause(&self, pause: bool) {
        self.privacy_pause.store(pause, Ordering::SeqCst);
    }

    pub fn privacy_paused(&self) -> bool {
        self.privacy_pause.load(Ordering::SeqCst)
    }

    fn ensure_file(&self) -> CoreResult<()> {
        let mut guard = self.file.lock().expect("logger file lock");
        if guard.is_some() {
            return Ok(());
        }
        if let Some(parent) = self.options.log_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| crate::error::CoreError::Storage(format!("log dir: {e}")))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.options.log_path)
            .map_err(|e| crate::error::CoreError::Storage(format!("log open: {e}")))?;
        *guard = Some(file);
        Ok(())
    }

    pub fn format_line(raw: &[u8], strip_ansi: bool) -> String {
        let text = if strip_ansi {
            strip_ansi_escapes(raw)
        } else {
            String::from_utf8_lossy(raw).into_owned()
        };
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        format!("[{ms}] {text}")
    }

    fn write_peer_line(&self, data: &[u8]) -> CoreResult<()> {
        if !self.enabled.load(Ordering::SeqCst) || self.privacy_paused() {
            return Ok(());
        }
        self.ensure_file()?;
        let line = Self::format_line(data, self.options.strip_ansi);
        let mut guard = self.file.lock().expect("logger file lock");
        if let Some(file) = guard.as_mut() {
            file.write_all(line.as_bytes())
                .and_then(|_| file.write_all(b"\n"))
                .map_err(|e| crate::error::CoreError::Storage(format!("log write: {e}")))?;
        }
        Ok(())
    }

    pub fn log_path(&self) -> &Path {
        &self.options.log_path
    }

    pub fn ingest_from_peer(&self, data: &[u8]) {
        let _ = self.write_peer_line(data);
    }

    pub fn ingest_to_peer(&self, data: &[u8]) {
        let _ = self.write_peer_line(data);
    }
}

#[async_trait]
impl SessionMiddleware for SessionLoggerMiddleware {
    async fn on_session_start(&self, _profile: &Profile) -> CoreResult<()> {
        Ok(())
    }

    async fn on_bytes_from_peer(&self, data: &mut Vec<u8>) -> CoreResult<()> {
        self.write_peer_line(data)?;
        Ok(())
    }

    async fn on_bytes_to_peer(&self, data: &mut Vec<u8>) -> CoreResult<()> {
        self.write_peer_line(data)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tempfile::tempdir;

    #[tokio::test]
    async fn logs_with_timestamps_and_strips_ansi() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("session.log");
        let logger = Arc::new(SessionLoggerMiddleware::new(SessionLoggerOptions {
            strip_ansi: true,
            log_path: path.clone(),
        }));
        logger.set_enabled(true);
        let mut data = b"\x1b[1mhi\x1b[0m".to_vec();
        logger.on_bytes_from_peer(&mut data).await.unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("hi"));
        assert!(!text.contains("\x1b"));
        assert!(text.starts_with('['));
    }

    #[tokio::test]
    async fn privacy_pause_suppresses_log() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("session.log");
        let logger = SessionLoggerMiddleware::new(SessionLoggerOptions {
            strip_ansi: false,
            log_path: path.clone(),
        });
        logger.set_enabled(true);
        logger.set_privacy_pause(true);
        let mut secret = b"password123".to_vec();
        logger.on_bytes_to_peer(&mut secret).await.unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn format_line_respects_strip_flag() {
        let line = SessionLoggerMiddleware::format_line(b"\x1b[31mx", false);
        assert!(line.contains("\x1b"));
        let line2 = SessionLoggerMiddleware::format_line(b"\x1b[31mx", true);
        assert_eq!(line2.split(']').nth(1).unwrap().trim(), "x");
    }
}
