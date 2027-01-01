//! Dedicated Tokio runtime + bounded channels bridging russh and GPUI.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, Receiver, Sender};
use gpui_kit::AsyncApp;
use parking_lot::Mutex as PMutex;
use tokio::runtime::Runtime;
use uuid::Uuid;
use wheelterm_core::{
    CoreError, Profile, ProfileId, RemoteDirEntry, TerminalSession, TransferCancellation,
    TransferProgress, TransportConfig, TunnelRule, TunnelSnapshot,
};
use wheelterm_terminal::{AlacrittyTerminalEngine, TerminalEngine, TerminalSize};
use wheelterm_transport_local::LocalShellSession;
use wheelterm_transport_serial::SerialTerminalSession;
use wheelterm_transport_ssh::{KnownHostsPolicy, SftpController, SshConnection, SshShellSession};

use crate::vm::{spawn_local_shell_session, spawn_serial_session, ApprovedFingerprintVerifier};

const EVENT_CAP: usize = 4096;
const COALESCE_MS: u64 = 12;

#[derive(Debug, Clone)]
pub enum UiSessionEvent {
    Output {
        slot: usize,
        bytes: Vec<u8>,
    },
    Resized {
        slot: usize,
        cols: u16,
        rows: u16,
    },
    Status {
        message: String,
    },
    UnknownHost {
        profile_id: ProfileId,
        host: String,
        port: u16,
        fingerprint_sha256: String,
        slot: usize,
        profile: Profile,
    },
    HostKeyChanged {
        host: String,
        port: u16,
    },
    Connected {
        profile_id: ProfileId,
    },
    ShellReady {
        profile_id: ProfileId,
        slot: usize,
    },
    TunnelsUpdated {
        profile_id: ProfileId,
        snapshots: Vec<TunnelSnapshot>,
    },
    Disconnected {
        profile_id: ProfileId,
    },
    SftpListing {
        profile_id: ProfileId,
        path: String,
        entries: Vec<RemoteDirEntry>,
        error: Option<String>,
    },
    SftpTransferProgress {
        task_id: Uuid,
        progress: TransferProgress,
    },
    SftpTransferFinished {
        task_id: Uuid,
        ok: bool,
        message: String,
    },
}

enum WorkerCmd {
    Connect {
        profile: Profile,
        profile_id: ProfileId,
        slot: usize,
    },
    OpenShell {
        profile_id: ProfileId,
        slot: usize,
    },
    CloseSlot {
        profile_id: ProfileId,
        slot: usize,
    },
    Write {
        slot: usize,
        data: Vec<u8>,
    },
    Resize {
        slot: usize,
        cols: u16,
        rows: u16,
    },
    OpenTunnel {
        profile_id: ProfileId,
        rule: TunnelRule,
    },
    CloseTunnel {
        profile_id: ProfileId,
        rule: TunnelRule,
    },
    RefreshTunnels {
        profile_id: ProfileId,
    },
    Disconnect {
        profile_id: ProfileId,
    },
    SftpListDir {
        profile_id: ProfileId,
        path: String,
    },
    SftpDownload {
        profile_id: ProfileId,
        task_id: Uuid,
        remote_path: String,
        local_path: PathBuf,
        cancel: TransferCancellation,
    },
    SftpUpload {
        profile_id: ProfileId,
        task_id: Uuid,
        local_path: PathBuf,
        remote_path: String,
        cancel: TransferCancellation,
    },
    Shutdown,
}

struct LiveConnection {
    conn: Arc<SshConnection>,
    shells: HashMap<usize, SshShellSession>,
}

enum NativeSlot {
    Local(LocalShellSession),
    Serial(SerialTerminalSession),
}

impl NativeSlot {
    async fn recv_output(&mut self) -> Option<Vec<u8>> {
        match self {
            NativeSlot::Local(s) => s.recv_output().await,
            NativeSlot::Serial(s) => s.recv_output().await,
        }
    }

    async fn write(&self, data: &[u8]) -> wheelterm_core::CoreResult<()> {
        match self {
            NativeSlot::Local(s) => s.write(data).await,
            NativeSlot::Serial(s) => s.write(data).await,
        }
    }

    async fn resize(&self, cols: u16, rows: u16) -> wheelterm_core::CoreResult<()> {
        match self {
            NativeSlot::Local(s) => s.resize(cols, rows).await,
            NativeSlot::Serial(s) => s.resize(cols, rows).await,
        }
    }

    async fn kill(self) {
        match self {
            NativeSlot::Local(s) => {
                let _ = s.kill().await;
            }
            NativeSlot::Serial(s) => {
                let _ = s.kill().await;
            }
        }
    }
}

pub struct SessionBridge {
    worker_tx: Sender<WorkerCmd>,
    ui_rx: Receiver<UiSessionEvent>,
    approved: Arc<std::sync::Mutex<HashSet<String>>>,
    pending_ui: Arc<PMutex<Vec<UiSessionEvent>>>,
    _runtime_thread: JoinHandle<()>,
}

impl SessionBridge {
    pub fn new(approved: Arc<std::sync::Mutex<HashSet<String>>>) -> Self {
        let (worker_tx, worker_rx) = bounded(512);
        let (ui_tx, ui_rx) = bounded(EVENT_CAP);
        let approved_worker = approved.clone();
        let pending_ui = Arc::new(PMutex::new(Vec::new()));
        let pending_poll = pending_ui.clone();
        let _runtime_thread = thread::spawn(move || worker_main(worker_rx, ui_tx, approved_worker));
        let ui_rx_clone = ui_rx.clone();
        thread::spawn(move || {
            while let Ok(ev) = ui_rx_clone.recv() {
                pending_poll.lock().push(ev);
            }
        });
        Self {
            worker_tx,
            ui_rx,
            approved,
            pending_ui,
            _runtime_thread,
        }
    }

    pub fn drain_events(&self) -> Vec<UiSessionEvent> {
        std::mem::take(&mut *self.pending_ui.lock())
    }

    pub fn approved_fingerprints(&self) -> Arc<std::sync::Mutex<HashSet<String>>> {
        self.approved.clone()
    }

    pub fn connect_profile(&self, profile: Profile, profile_id: ProfileId, slot: usize) {
        let _ = self.worker_tx.send(WorkerCmd::Connect {
            profile,
            profile_id,
            slot,
        });
    }

    pub fn open_shell(&self, profile_id: ProfileId, slot: usize) {
        let _ = self
            .worker_tx
            .send(WorkerCmd::OpenShell { profile_id, slot });
    }

    pub fn close_slot(&self, profile_id: ProfileId, slot: usize) {
        let _ = self
            .worker_tx
            .send(WorkerCmd::CloseSlot { profile_id, slot });
    }

    pub fn write(&self, slot: usize, data: &[u8]) {
        self.write_slots(&[slot], data);
    }

    pub fn write_slots(&self, slots: &[usize], data: &[u8]) {
        for slot in slots {
            let _ = self.worker_tx.send(WorkerCmd::Write {
                slot: *slot,
                data: data.to_vec(),
            });
        }
    }

    pub fn resize(&self, slot: usize, cols: u16, rows: u16) {
        let _ = self.worker_tx.send(WorkerCmd::Resize { slot, cols, rows });
    }

    pub fn open_tunnel(&self, profile_id: ProfileId, rule: TunnelRule) {
        let _ = self
            .worker_tx
            .send(WorkerCmd::OpenTunnel { profile_id, rule });
    }

    pub fn close_tunnel(&self, profile_id: ProfileId, rule: TunnelRule) {
        let _ = self
            .worker_tx
            .send(WorkerCmd::CloseTunnel { profile_id, rule });
    }

    pub fn refresh_tunnels(&self, profile_id: ProfileId) {
        let _ = self
            .worker_tx
            .send(WorkerCmd::RefreshTunnels { profile_id });
    }

    pub fn disconnect(&self, profile_id: ProfileId) {
        let _ = self.worker_tx.send(WorkerCmd::Disconnect { profile_id });
    }

    pub fn sftp_list_dir(&self, profile_id: ProfileId, path: String) {
        let _ = self
            .worker_tx
            .send(WorkerCmd::SftpListDir { profile_id, path });
    }

    pub fn sftp_download(
        &self,
        profile_id: ProfileId,
        task_id: Uuid,
        remote_path: String,
        local_path: PathBuf,
        cancel: TransferCancellation,
    ) {
        let _ = self.worker_tx.send(WorkerCmd::SftpDownload {
            profile_id,
            task_id,
            remote_path,
            local_path,
            cancel,
        });
    }

    pub fn sftp_upload(
        &self,
        profile_id: ProfileId,
        task_id: Uuid,
        local_path: PathBuf,
        remote_path: String,
        cancel: TransferCancellation,
    ) {
        let _ = self.worker_tx.send(WorkerCmd::SftpUpload {
            profile_id,
            task_id,
            local_path,
            remote_path,
            cancel,
        });
    }

    pub async fn run_event_loop(&self, cx: &mut AsyncApp) {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(COALESCE_MS))
                .await;
        }
    }
}

fn make_policy(approved: Arc<std::sync::Mutex<HashSet<String>>>) -> KnownHostsPolicy {
    let path = wheelterm_core::WheeltermPaths::resolve()
        .map(|p| p.known_hosts_path())
        .unwrap_or_else(|_| std::env::temp_dir().join("wheelterm").join("known_hosts"));
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    KnownHostsPolicy {
        store: wheelterm_transport_ssh::KnownHostsStore::with_path(path),
        verifier: Arc::new(ApprovedFingerprintVerifier::new(approved)),
        learn_on_approve: true,
    }
}

fn worker_main(
    worker_rx: Receiver<WorkerCmd>,
    ui_tx: Sender<UiSessionEvent>,
    approved: Arc<std::sync::Mutex<HashSet<String>>>,
) {
    let policy = make_policy(approved);
    let rt = Runtime::new().expect("tokio runtime");
    rt.block_on(async move {
        let mut connections: HashMap<ProfileId, LiveConnection> = HashMap::new();
        let mut native_slots: HashMap<usize, NativeSlot> = HashMap::new();
        let mut slot_owner: HashMap<usize, ProfileId> = HashMap::new();
        let mut engines: HashMap<usize, AlacrittyTerminalEngine> = HashMap::new();
        let mut sftp_handles: HashMap<ProfileId, Arc<SftpController>> = HashMap::new();

        while let Ok(cmd) = worker_rx.recv() {
            match cmd {
                WorkerCmd::Shutdown => break,
                WorkerCmd::Connect {
                    profile,
                    profile_id,
                    slot,
                } => {
                    match &profile.transport {
                        TransportConfig::LocalShell(_) | TransportConfig::Serial(_) => {
                            connect_native_transport(
                                &profile,
                                profile_id,
                                slot,
                                &mut native_slots,
                                &mut slot_owner,
                                &ui_tx,
                            )
                            .await;
                            continue;
                        }
                        TransportConfig::Ssh(_) => {}
                    }
                    if connections.contains_key(&profile_id) {
                        open_shell(&mut connections, &mut slot_owner, &ui_tx, profile_id, slot)
                            .await;
                        continue;
                    }
                    let (host, port) = ssh_endpoint(&profile);
                    match SshConnection::connect(&profile, policy.clone()).await {
                        Ok(conn) => {
                            connections.insert(
                                profile_id,
                                LiveConnection {
                                    conn: Arc::new(conn),
                                    shells: HashMap::new(),
                                },
                            );
                            let _ = ui_tx.send(UiSessionEvent::Connected { profile_id });
                            open_shell(&mut connections, &mut slot_owner, &ui_tx, profile_id, slot)
                                .await;
                            push_tunnels(&connections, &ui_tx, profile_id).await;
                        }
                        Err(CoreError::UnknownSshHost { fingerprint_sha256 }) => {
                            let _ = ui_tx.send(UiSessionEvent::UnknownHost {
                                profile_id,
                                host,
                                port,
                                fingerprint_sha256,
                                slot,
                                profile,
                            });
                        }
                        Err(CoreError::SshHostKeyChanged { host, port }) => {
                            let _ = ui_tx.send(UiSessionEvent::HostKeyChanged { host, port });
                        }
                        Err(err) => {
                            let _ = ui_tx.send(UiSessionEvent::Status {
                                message: format!("SSH connect failed: {err}"),
                            });
                        }
                    }
                }
                WorkerCmd::OpenShell { profile_id, slot } => {
                    open_shell(&mut connections, &mut slot_owner, &ui_tx, profile_id, slot).await;
                }
                WorkerCmd::CloseSlot { profile_id, slot } => {
                    slot_owner.remove(&slot);
                    engines.remove(&slot);
                    if let Some(native) = native_slots.remove(&slot) {
                        native.kill().await;
                        if !slot_owner.values().any(|p| *p == profile_id) {
                            let _ = ui_tx.send(UiSessionEvent::Disconnected { profile_id });
                        }
                    } else if let Some(live) = connections.get_mut(&profile_id) {
                        if let Some(shell) = live.shells.remove(&slot) {
                            shell.close();
                        }
                        let _ = live.conn.maybe_disconnect_if_idle().await;
                        if live.conn.is_disconnected() {
                            connections.remove(&profile_id);
                            sftp_handles.remove(&profile_id);
                            let _ = ui_tx.send(UiSessionEvent::Disconnected { profile_id });
                        }
                    }
                }
                WorkerCmd::Write { slot, data } => {
                    if let Some(native) = native_slots.get(&slot) {
                        let _ = native.write(&data).await;
                    } else if let Some(profile_id) = slot_owner.get(&slot) {
                        if let Some(live) = connections.get(profile_id) {
                            if let Some(shell) = live.shells.get(&slot) {
                                let _ = shell.write(&data).await;
                            }
                        }
                    }
                }
                WorkerCmd::Resize { slot, cols, rows } => {
                    if let Some(native) = native_slots.get(&slot) {
                        let _ = native.resize(cols, rows).await;
                    } else if let Some(profile_id) = slot_owner.get(&slot) {
                        if let Some(live) = connections.get(profile_id) {
                            if let Some(shell) = live.shells.get(&slot) {
                                let _ = shell.resize(cols, rows).await;
                            }
                        }
                    }
                    if let Some(engine) = engines.get_mut(&slot) {
                        let _ = engine.resize(TerminalSize { cols, rows });
                        let _ = ui_tx.send(UiSessionEvent::Resized { slot, cols, rows });
                    }
                }
                WorkerCmd::OpenTunnel { profile_id, rule } => {
                    if let Some(live) = connections.get(&profile_id) {
                        match live.conn.open_tunnel(rule).await {
                            Ok(()) => push_tunnels(&connections, &ui_tx, profile_id).await,
                            Err(err) => {
                                let _ = ui_tx.send(UiSessionEvent::Status {
                                    message: format!("tunnel open failed: {err}"),
                                });
                            }
                        }
                    }
                }
                WorkerCmd::CloseTunnel { profile_id, rule } => {
                    if let Some(live) = connections.get(&profile_id) {
                        let _ = live.conn.close_tunnel(&rule).await;
                        push_tunnels(&connections, &ui_tx, profile_id).await;
                    }
                }
                WorkerCmd::RefreshTunnels { profile_id } => {
                    push_tunnels(&connections, &ui_tx, profile_id).await;
                }
                WorkerCmd::Disconnect { profile_id } => {
                    if let Some(live) = connections.remove(&profile_id) {
                        for (_, shell) in live.shells {
                            shell.close();
                        }
                        let _ = live.conn.close().await;
                        sftp_handles.remove(&profile_id);
                        let _ = ui_tx.send(UiSessionEvent::Disconnected { profile_id });
                    }
                }
                WorkerCmd::SftpListDir { profile_id, path } => {
                    let Some(live) = connections.get(&profile_id) else {
                        let _ = ui_tx.send(UiSessionEvent::SftpListing {
                            profile_id,
                            path,
                            entries: Vec::new(),
                            error: Some("Connect an SSH session first".into()),
                        });
                        continue;
                    };
                    let ctrl = sftp_for(live.conn.clone(), &mut sftp_handles, profile_id);
                    let ui = ui_tx.clone();
                    let path_for_evt = path.clone();
                    tokio::spawn(async move {
                        match ctrl.list_remote_dir(&path).await {
                            Ok(entries) => {
                                let _ = ui.send(UiSessionEvent::SftpListing {
                                    profile_id,
                                    path: path_for_evt,
                                    entries,
                                    error: None,
                                });
                            }
                            Err(err) => {
                                let _ = ui.send(UiSessionEvent::SftpListing {
                                    profile_id,
                                    path: path_for_evt,
                                    entries: Vec::new(),
                                    error: Some(err.to_string()),
                                });
                            }
                        }
                    });
                }
                WorkerCmd::SftpDownload {
                    profile_id,
                    task_id,
                    remote_path,
                    local_path,
                    cancel,
                } => {
                    let Some(live) = connections.get(&profile_id) else {
                        let _ = ui_tx.send(UiSessionEvent::SftpTransferFinished {
                            task_id,
                            ok: false,
                            message: "No active SSH session for SFTP".into(),
                        });
                        continue;
                    };
                    let ctrl = sftp_for(live.conn.clone(), &mut sftp_handles, profile_id);
                    spawn_transfer(
                        ui_tx.clone(),
                        task_id,
                        ctrl,
                        remote_path,
                        Some(local_path),
                        None,
                        cancel,
                        true,
                    );
                }
                WorkerCmd::SftpUpload {
                    profile_id,
                    task_id,
                    local_path,
                    remote_path,
                    cancel,
                } => {
                    let Some(live) = connections.get(&profile_id) else {
                        let _ = ui_tx.send(UiSessionEvent::SftpTransferFinished {
                            task_id,
                            ok: false,
                            message: "No active SSH session for SFTP".into(),
                        });
                        continue;
                    };
                    let ctrl = sftp_for(live.conn.clone(), &mut sftp_handles, profile_id);
                    spawn_transfer(
                        ui_tx.clone(),
                        task_id,
                        ctrl,
                        remote_path,
                        None,
                        Some(local_path),
                        cancel,
                        false,
                    );
                }
            }

            pump_outputs(
                &mut connections,
                &mut native_slots,
                &slot_owner,
                &mut engines,
                &ui_tx,
            )
            .await;
        }
    });
}

async fn connect_native_transport(
    profile: &Profile,
    profile_id: ProfileId,
    slot: usize,
    native_slots: &mut HashMap<usize, NativeSlot>,
    slot_owner: &mut HashMap<usize, ProfileId>,
    ui_tx: &Sender<UiSessionEvent>,
) {
    let result = match &profile.transport {
        TransportConfig::LocalShell(_) => spawn_local_shell_session(profile)
            .await
            .map(NativeSlot::Local),
        TransportConfig::Serial(_) => spawn_serial_session(profile).await.map(NativeSlot::Serial),
        _ => Err(CoreError::Transport("unsupported native transport".into())),
    };
    match result {
        Ok(native) => {
            native_slots.insert(slot, native);
            slot_owner.insert(slot, profile_id);
            let _ = ui_tx.send(UiSessionEvent::Connected { profile_id });
            let _ = ui_tx.send(UiSessionEvent::ShellReady { profile_id, slot });
        }
        Err(err) => {
            let _ = ui_tx.send(UiSessionEvent::Status {
                message: format!("Connect failed: {err}"),
            });
        }
    }
}

fn ssh_endpoint(profile: &Profile) -> (String, u16) {
    match &profile.transport {
        wheelterm_core::TransportConfig::Ssh(ssh) => (ssh.host.clone(), ssh.port),
        _ => (String::new(), 22),
    }
}

async fn open_shell(
    connections: &mut HashMap<ProfileId, LiveConnection>,
    slot_owner: &mut HashMap<usize, ProfileId>,
    ui_tx: &Sender<UiSessionEvent>,
    profile_id: ProfileId,
    slot: usize,
) {
    let Some(live) = connections.get_mut(&profile_id) else {
        let _ = ui_tx.send(UiSessionEvent::Status {
            message: "no active connection for profile".into(),
        });
        return;
    };
    match live.conn.open_shell(80, 24).await {
        Ok(shell) => {
            live.shells.insert(slot, shell);
            slot_owner.insert(slot, profile_id);
            let _ = ui_tx.send(UiSessionEvent::ShellReady { profile_id, slot });
        }
        Err(err) => {
            let _ = ui_tx.send(UiSessionEvent::Status {
                message: format!("Shell open failed: {err}"),
            });
        }
    }
}

fn sftp_for(
    conn: Arc<SshConnection>,
    cache: &mut HashMap<ProfileId, Arc<SftpController>>,
    profile_id: ProfileId,
) -> Arc<SftpController> {
    cache
        .entry(profile_id)
        .or_insert_with(|| Arc::new(SftpController::new(conn)))
        .clone()
}

fn spawn_transfer(
    ui_tx: Sender<UiSessionEvent>,
    task_id: Uuid,
    ctrl: Arc<SftpController>,
    remote_path: String,
    local_download: Option<PathBuf>,
    local_upload: Option<PathBuf>,
    cancel: TransferCancellation,
    is_download: bool,
) {
    tokio::spawn(async move {
        let progress: Arc<dyn Fn(TransferProgress) + Send + Sync> = {
            let ui_tx = ui_tx.clone();
            Arc::new(move |progress: TransferProgress| {
                let _ = ui_tx.send(UiSessionEvent::SftpTransferProgress { task_id, progress });
            })
        };
        let result = if is_download {
            let local = local_download.expect("download local path");
            ctrl.download_file(&remote_path, &local, Some(progress.as_ref()), &cancel)
                .await
        } else {
            let local = local_upload.expect("upload local path");
            ctrl.upload_file(&local, &remote_path, Some(progress.as_ref()), &cancel)
                .await
        };
        match result {
            Ok(()) => {
                let _ = ui_tx.send(UiSessionEvent::SftpTransferFinished {
                    task_id,
                    ok: true,
                    message: if is_download {
                        format!("Downloaded {remote_path}")
                    } else {
                        format!("Uploaded to {remote_path}")
                    },
                });
            }
            Err(err) => {
                let _ = ui_tx.send(UiSessionEvent::SftpTransferFinished {
                    task_id,
                    ok: false,
                    message: err.to_string(),
                });
            }
        }
    });
}

async fn push_tunnels(
    connections: &HashMap<ProfileId, LiveConnection>,
    ui_tx: &Sender<UiSessionEvent>,
    profile_id: ProfileId,
) {
    if let Some(live) = connections.get(&profile_id) {
        let snapshots = live.conn.list_tunnels().await;
        let _ = ui_tx.send(UiSessionEvent::TunnelsUpdated {
            profile_id,
            snapshots,
        });
    }
}

async fn pump_outputs(
    connections: &mut HashMap<ProfileId, LiveConnection>,
    native_slots: &mut HashMap<usize, NativeSlot>,
    slot_owner: &HashMap<usize, ProfileId>,
    engines: &mut HashMap<usize, AlacrittyTerminalEngine>,
    ui_tx: &Sender<UiSessionEvent>,
) {
    let slots: Vec<usize> = slot_owner.keys().copied().collect();
    for slot in slots {
        if let Some(native) = native_slots.get_mut(&slot) {
            while let Some(bytes) = native.recv_output().await {
                let engine = engines
                    .entry(slot)
                    .or_insert_with(|| AlacrittyTerminalEngine::new(80, 24));
                let _ = engine.write_bytes(&bytes);
                let _ = ui_tx.send(UiSessionEvent::Output { slot, bytes });
            }
            continue;
        }
        let Some(profile_id) = slot_owner.get(&slot) else {
            continue;
        };
        let Some(live) = connections.get_mut(profile_id) else {
            continue;
        };
        let Some(shell) = live.shells.get_mut(&slot) else {
            continue;
        };
        while let Some(bytes) = shell.recv_output().await {
            let engine = engines
                .entry(slot)
                .or_insert_with(|| AlacrittyTerminalEngine::new(80, 24));
            let _ = engine.write_bytes(&bytes);
            let _ = ui_tx.send(UiSessionEvent::Output { slot, bytes });
        }
    }
}
