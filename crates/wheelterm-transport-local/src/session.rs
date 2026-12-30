//! PTY-backed local shell session.

use std::io::{Read, Write};
use std::sync::Arc;

use async_trait::async_trait;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use tokio::sync::{mpsc, Mutex};
use wheelterm_core::{
    CoreError, CoreResult, LocalShellTransportConfig, SessionHandle, TerminalSession,
};

struct Inner {
    handle: SessionHandle,
    write_tx: mpsc::Sender<Vec<u8>>,
    child: Mutex<Option<Box<dyn portable_pty::Child + Send + Sync>>>,
    master: Mutex<Option<Box<dyn portable_pty::MasterPty + Send>>>,
    shutdown: Mutex<bool>,
}

pub struct LocalShellSession {
    inner: Arc<Inner>,
    pub output_rx: mpsc::Receiver<Vec<u8>>,
    io_join: Mutex<Option<tokio::task::JoinHandle<()>>>,
    exit_rx: Mutex<Option<mpsc::Receiver<i32>>>,
}

impl LocalShellSession {
    pub fn spawn(handle: SessionHandle, config: LocalShellTransportConfig) -> CoreResult<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| CoreError::Transport(format!("pty open: {e}")))?;

        let cmd = command_from_config(&config);
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| CoreError::Transport(format!("pty spawn: {e}")))?;

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| CoreError::Transport(format!("pty reader: {e}")))?;
        let mut writer = pair
            .master
            .take_writer()
            .map_err(|e| CoreError::Transport(format!("pty writer: {e}")))?;

        let (output_tx, output_rx) = mpsc::channel(256);
        let (write_tx, mut write_rx) = mpsc::channel::<Vec<u8>>(64);
        let (exit_tx, exit_rx) = mpsc::channel(1);

        let inner = Arc::new(Inner {
            handle: handle.clone(),
            write_tx,
            child: Mutex::new(Some(child)),
            master: Mutex::new(Some(pair.master)),
            shutdown: Mutex::new(false),
        });

        let read_inner = inner.clone();
        let io_join = tokio::task::spawn_blocking(move || {
            let mut buf = [0u8; 4096];
            loop {
                if *read_inner.shutdown.blocking_lock() {
                    break;
                }
                if let Ok(n) = reader.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if output_tx.blocking_send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
                while let Ok(data) = write_rx.try_recv() {
                    if writer.write_all(&data).is_err() {
                        return;
                    }
                }
            }
            if let Some(mut child) = read_inner.child.blocking_lock().take() {
                let code = child
                    .wait()
                    .ok()
                    .map(|s| s.exit_code() as i32)
                    .unwrap_or(-1);
                let _ = exit_tx.blocking_send(code);
            }
        });

        Ok(Self {
            inner,
            output_rx,
            io_join: Mutex::new(Some(io_join)),
            exit_rx: Mutex::new(Some(exit_rx)),
        })
    }

    pub async fn recv_output(&mut self) -> Option<Vec<u8>> {
        self.output_rx.recv().await
    }

    pub async fn wait_exit(&mut self) -> Option<i32> {
        if let Some(rx) = self.exit_rx.lock().await.as_mut() {
            rx.recv().await
        } else {
            None
        }
    }

    pub fn inner_handle(&self) -> &SessionHandle {
        &self.inner.handle
    }
}

fn command_from_config(config: &LocalShellTransportConfig) -> CommandBuilder {
    let shell = config.shell.clone().unwrap_or_else(default_shell);
    let mut cmd = CommandBuilder::new(shell);
    for arg in &config.args {
        cmd.arg(arg);
    }
    if let Some(cwd) = &config.cwd {
        cmd.cwd(cwd);
    }
    for (k, v) in &config.env {
        cmd.env(k, v);
    }
    cmd
}

fn default_shell() -> String {
    #[cfg(windows)]
    {
        std::env::var("COMSPEC").unwrap_or_else(|_| String::from(r"C:\Windows\System32\cmd.exe"))
    }
    #[cfg(not(windows))]
    {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into())
    }
}

#[async_trait]
impl TerminalSession for LocalShellSession {
    fn handle(&self) -> &SessionHandle {
        &self.inner.handle
    }

    async fn write(&self, data: &[u8]) -> CoreResult<()> {
        self.inner
            .write_tx
            .send(data.to_vec())
            .await
            .map_err(|e| CoreError::Transport(format!("pty write channel: {e}")))?;
        Ok(())
    }

    async fn resize(&self, cols: u16, rows: u16) -> CoreResult<()> {
        if let Some(master) = self.inner.master.lock().await.as_ref() {
            master
                .resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                })
                .map_err(|e| CoreError::Transport(format!("pty resize: {e}")))?;
        }
        Ok(())
    }

    async fn kill(&self) -> CoreResult<()> {
        *self.inner.shutdown.lock().await = true;
        if let Some(mut child) = self.inner.child.lock().await.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.inner.master.lock().await.take();
        if let Some(join) = self.io_join.lock().await.take() {
            let _ = join.await;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shell_nonempty() {
        assert!(!default_shell().is_empty());
    }
}
