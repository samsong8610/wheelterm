//! Dedicated Tokio runtime + bounded channels bridging russh and GPUI.

#![allow(dead_code)]

use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, Receiver, Sender, TryRecvError};
use gpui_kit::AsyncApp;
use tokio::runtime::Runtime;
use wheelterm_core::Profile;
use wheelterm_terminal::{AlacrittyTerminalEngine, TerminalEngine, TerminalSize};
use wheelterm_transport_ssh::{SshConnection, SshProvider, TrustUnknownHostVerifier};

const EVENT_CAP: usize = 2048;
const COALESCE_MS: u64 = 12;

#[derive(Debug)]
pub enum UiSessionEvent {
    Output { slot: usize, bytes: Vec<u8> },
    Resized { slot: usize, cols: u16, rows: u16 },
    Status { message: String },
}

enum WorkerCmd {
    Connect(Profile),
    Write { slot: usize, data: Vec<u8> },
    Resize { slot: usize, cols: u16, rows: u16 },
    Shutdown,
}

pub struct SessionBridge {
    worker_tx: Sender<WorkerCmd>,
    ui_rx: Receiver<UiSessionEvent>,
    _runtime_thread: JoinHandle<()>,
}

impl SessionBridge {
    pub fn new() -> Self {
        let (worker_tx, worker_rx) = bounded(256);
        let (ui_tx, ui_rx) = bounded(EVENT_CAP);
        let _runtime_thread = thread::spawn(move || worker_main(worker_rx, ui_tx));
        Self {
            worker_tx,
            ui_rx,
            _runtime_thread,
        }
    }

    pub fn connect(&self, profile: Profile) {
        let _ = self.worker_tx.send(WorkerCmd::Connect(profile));
    }

    pub fn write(&self, slot: usize, data: &[u8]) {
        let _ = self.worker_tx.send(WorkerCmd::Write {
            slot,
            data: data.to_vec(),
        });
    }

    pub fn resize(&self, slot: usize, cols: u16, rows: u16) {
        let _ = self.worker_tx.send(WorkerCmd::Resize { slot, cols, rows });
    }

    pub async fn run_event_loop(&self, cx: &mut AsyncApp) {
        let ui_rx = self.ui_rx.clone();
        loop {
            let deadline = Instant::now() + Duration::from_millis(COALESCE_MS);
            while Instant::now() < deadline {
                match ui_rx.try_recv() {
                    Ok(_ev) => {}
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(1))
                            .await;
                    }
                    Err(TryRecvError::Disconnected) => return,
                }
            }
        }
    }
}

fn worker_main(worker_rx: Receiver<WorkerCmd>, ui_tx: Sender<UiSessionEvent>) {
    let rt = Runtime::new().expect("tokio runtime");
    rt.block_on(async move {
        let provider = SshProvider::with_verifier(Arc::new(TrustUnknownHostVerifier));
        let mut engines = [
            AlacrittyTerminalEngine::new(80, 24),
            AlacrittyTerminalEngine::new(80, 24),
        ];
        let mut shells = [None, None];

        while let Ok(cmd) = worker_rx.recv() {
            match cmd {
                WorkerCmd::Shutdown => break,
                WorkerCmd::Connect(profile) => {
                    let policy = wheelterm_transport_ssh::host_key::test_known_hosts_path(
                        std::env::temp_dir().as_path(),
                    );
                    match SshConnection::connect(&profile, policy).await {
                        Ok(conn) => {
                            let conn = Arc::new(conn);
                            for (slot, shell_slot) in shells.iter_mut().enumerate().take(2) {
                                match conn.open_shell(80, 24).await {
                                    Ok(shell) => {
                                        *shell_slot = Some(shell);
                                        let _ = ui_tx.send(UiSessionEvent::Status {
                                            message: format!("Shell {slot} ready"),
                                        });
                                    }
                                    Err(err) => {
                                        let _ = ui_tx.send(UiSessionEvent::Status {
                                            message: format!("Shell open failed: {err}"),
                                        });
                                    }
                                }
                            }
                        }
                        Err(err) => {
                            let _ = ui_tx.send(UiSessionEvent::Status {
                                message: format!("SSH connect failed: {err}"),
                            });
                        }
                    }
                    let _ = provider;
                }
                WorkerCmd::Write { slot, data } => {
                    if let Some(shell) = shells[slot].as_ref() {
                        let _ = shell.write(&data).await;
                    }
                }
                WorkerCmd::Resize { slot, cols, rows } => {
                    if let Some(shell) = shells[slot].as_mut() {
                        let _ = shell.resize(cols, rows).await;
                    }
                    engines[slot].resize(TerminalSize { cols, rows }).ok();
                    let _ = ui_tx.send(UiSessionEvent::Resized { slot, cols, rows });
                }
            }
            for slot in 0..2 {
                if let Some(shell) = shells[slot].as_mut() {
                    while let Some(bytes) = shell.recv_output().await {
                        let _ = engines[slot].write_bytes(&bytes);
                        let _ = ui_tx.send(UiSessionEvent::Output { slot, bytes });
                    }
                }
            }
        }
    });
}
