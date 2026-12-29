//! SSH connection lifecycle and multiplexing.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::RwLock;
use russh::client::{self, connect, Config};
use russh::keys::agent::client::AgentClient;
use russh::keys::{load_secret_key, PrivateKeyWithHashAlg};
use tokio::sync::{mpsc, Mutex};
use tokio::task::AbortHandle;
use tracing::warn;
use wheelterm_core::{CoreError, CoreResult, Profile, TransportConfig, TunnelRule, TunnelSnapshot};

use crate::handler::{RemoteForwardEntry, WheeltermSshHandler};
use crate::host_key::{KnownHostVerdict, KnownHostsPolicy};
use crate::tunnel::TunnelManager;

type ClientHandle = client::Handle<WheeltermSshHandler>;

const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);

pub struct SshConnection {
    pub host: String,
    pub port: u16,
    pub username: String,
    agent_forwarding: bool,
    pub(crate) handle: Arc<Mutex<ClientHandle>>,
    tunnels: Arc<Mutex<TunnelManager>>,
    #[allow(dead_code)]
    remote_whitelist: Arc<RwLock<Vec<RemoteForwardEntry>>>,
    disconnected: Arc<AtomicBool>,
    shell_tasks: Arc<Mutex<Vec<AbortHandle>>>,
    open_shells: Arc<AtomicUsize>,
}

pub struct SshShellSession {
    pub id: uuid::Uuid,
    write_tx: mpsc::Sender<Vec<u8>>,
    pub output_rx: mpsc::Receiver<Vec<u8>>,
    resize_tx: mpsc::Sender<(u16, u16)>,
    abort_handles: Vec<AbortHandle>,
    open_shells: Arc<AtomicUsize>,
}

impl std::fmt::Debug for SshShellSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SshShellSession")
            .field("id", &self.id)
            .finish()
    }
}

impl SshConnection {
    pub fn from_profile(profile: &Profile) -> CoreResult<Self> {
        let TransportConfig::Ssh(cfg) = &profile.transport else {
            return Err(CoreError::InvalidProfile("not ssh".into()));
        };
        if cfg.host.is_empty() {
            return Err(CoreError::InvalidProfile("host required".into()));
        }
        Err(CoreError::InvalidProfile(
            "use SshConnection::connect for live sessions".into(),
        ))
    }

    pub async fn connect(profile: &Profile, policy: KnownHostsPolicy) -> CoreResult<Self> {
        let TransportConfig::Ssh(cfg) = &profile.transport else {
            return Err(CoreError::InvalidProfile("not ssh".into()));
        };
        if cfg.host.is_empty() {
            return Err(CoreError::InvalidProfile("host required".into()));
        }

        let remote_whitelist = Arc::new(RwLock::new(Vec::<RemoteForwardEntry>::new()));
        let disconnected = Arc::new(AtomicBool::new(false));
        let last_verdict = Arc::new(RwLock::new(None));

        let handler = WheeltermSshHandler {
            host: cfg.host.clone(),
            port: cfg.port,
            policy,
            remote_whitelist: remote_whitelist.clone(),
            last_verdict: last_verdict.clone(),
            disconnected: disconnected.clone(),
        };

        let mut config = Config::default();
        config.inactivity_timeout = Some(Duration::from_secs(300));
        config.keepalive_interval = Some(KEEPALIVE_INTERVAL);
        let config = Arc::new(config);
        let addr = format!("{}:{}", cfg.host, cfg.port);
        let handler_for_error = handler.clone();
        let session = match connect(config, &addr, handler).await {
            Ok(session) => session,
            Err(e) => {
                return Err(map_connect_error(
                    &handler_for_error,
                    &cfg.host,
                    cfg.port,
                    e,
                ));
            }
        };

        let mut session = session;
        authenticate(&mut session, cfg).await?;

        let handle = Arc::new(Mutex::new(session));
        let mut tunnel_mgr = TunnelManager::new(handle.clone(), remote_whitelist.clone());
        tunnel_mgr.start_all(&cfg.tunnels).await?;
        let tunnels = Arc::new(Mutex::new(tunnel_mgr));

        Ok(Self {
            host: cfg.host.clone(),
            port: cfg.port,
            username: cfg.username.clone(),
            agent_forwarding: cfg.agent_forwarding,
            handle,
            tunnels,
            remote_whitelist,
            disconnected,
            shell_tasks: Arc::new(Mutex::new(Vec::new())),
            open_shells: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub fn is_disconnected(&self) -> bool {
        self.disconnected.load(Ordering::Acquire)
    }

    pub async fn open_tunnel(&self, rule: TunnelRule) -> CoreResult<()> {
        self.tunnels.lock().await.start_rule(rule).await
    }

    pub async fn close_tunnel(&self, rule: &TunnelRule) -> CoreResult<()> {
        self.tunnels.lock().await.close_rule(rule).await
    }

    pub async fn list_tunnels(&self) -> Vec<TunnelSnapshot> {
        self.tunnels.lock().await.list()
    }

    pub async fn close(&self) -> CoreResult<()> {
        self.tunnels.lock().await.close_all().await?;
        for abort in self.shell_tasks.lock().await.drain(..) {
            abort.abort();
        }
        let _ = self
            .handle
            .lock()
            .await
            .disconnect(russh::Disconnect::ByApplication, "", "")
            .await;
        self.disconnected.store(true, Ordering::Release);
        Ok(())
    }

    pub async fn open_shell(&self, cols: u16, rows: u16) -> CoreResult<SshShellSession> {
        let handle = self.handle.lock().await;
        let channel = handle
            .channel_open_session()
            .await
            .map_err(|e| CoreError::Transport(format!("open shell: {e}")))?;

        if self.agent_forwarding {
            channel
                .agent_forward(true)
                .await
                .map_err(|e| CoreError::Transport(format!("agent forward: {e}")))?;
        }

        channel
            .request_pty(false, "xterm-256color", cols as u32, rows as u32, 0, 0, &[])
            .await
            .map_err(|e| CoreError::Transport(format!("pty: {e}")))?;
        channel
            .request_shell(true)
            .await
            .map_err(|e| CoreError::Transport(format!("shell: {e}")))?;

        drop(handle);

        let (output_tx, output_rx) = mpsc::channel(512);
        let (write_tx, mut write_rx) = mpsc::channel::<Vec<u8>>(256);
        let (resize_tx, mut resize_rx) = mpsc::channel::<(u16, u16)>(8);

        let (read_half, write_half) = channel.split();
        let write_half = Arc::new(Mutex::new(write_half));

        let writer_task = {
            let writer = write_half.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        Some(data) = write_rx.recv() => {
                            if writer.lock().await.data(&data[..]).await.is_err() {
                                break;
                            }
                        }
                        Some((c, r)) = resize_rx.recv() => {
                            let _ = writer.lock().await.window_change(c as u32, r as u32, 0, 0).await;
                        }
                        else => break,
                    }
                }
            })
        };

        let pump_task = tokio::spawn(async move {
            crate::handler::pump_channel(read_half, output_tx).await;
        });

        let abort_handles = vec![writer_task.abort_handle(), pump_task.abort_handle()];
        self.open_shells.fetch_add(1, Ordering::Relaxed);
        let open_shells = self.open_shells.clone();

        Ok(SshShellSession {
            id: uuid::Uuid::new_v4(),
            write_tx,
            output_rx,
            resize_tx,
            abort_handles,
            open_shells,
        })
    }

    pub fn active_shell_count(&self) -> usize {
        self.open_shells.load(Ordering::Relaxed)
    }

    pub async fn maybe_disconnect_if_idle(&self) -> CoreResult<()> {
        let shells = self.active_shell_count();
        let tunnels = self.list_tunnels().await.into_iter().any(|t| t.active);
        if shells == 0 && !tunnels {
            self.close().await?;
        }
        Ok(())
    }

    pub async fn active_tunnel_rules(&self) -> Vec<TunnelRule> {
        self.list_tunnels()
            .await
            .into_iter()
            .map(|snapshot| snapshot.rule)
            .collect()
    }
}

impl SshShellSession {
    pub fn close(self) {
        for abort in self.abort_handles {
            abort.abort();
        }
        self.open_shells.fetch_sub(1, Ordering::Relaxed);
    }

    pub async fn write(&self, data: &[u8]) -> CoreResult<()> {
        self.write_tx
            .try_send(data.to_vec())
            .map_err(|_| CoreError::Transport("shell write queue full".into()))
    }

    pub async fn resize(&self, cols: u16, rows: u16) -> CoreResult<()> {
        self.resize_tx
            .send((cols, rows))
            .await
            .map_err(|_| CoreError::Transport("shell closed".into()))
    }

    pub async fn recv_output(&mut self) -> Option<Vec<u8>> {
        self.output_rx.recv().await
    }
}

fn map_connect_error(
    handler: &WheeltermSshHandler,
    host: &str,
    port: u16,
    err: russh::Error,
) -> CoreError {
    if let Some(verdict) = handler.last_verdict.read().clone() {
        match verdict {
            KnownHostVerdict::Unknown { fingerprint_sha256 } => {
                return CoreError::UnknownSshHost { fingerprint_sha256 };
            }
            KnownHostVerdict::KeyChanged { .. } => {
                return CoreError::SshHostKeyChanged {
                    host: host.to_string(),
                    port,
                };
            }
            KnownHostVerdict::Trusted => {}
        }
    }
    CoreError::Transport(format!("ssh connect: {err}"))
}

async fn authenticate(
    session: &mut ClientHandle,
    cfg: &wheelterm_core::SshTransportConfig,
) -> CoreResult<()> {
    if cfg.username.is_empty() {
        return Err(CoreError::InvalidProfile("username required".into()));
    }

    if let Some(path) = cfg.private_key_path.as_ref().filter(|p| !p.is_empty()) {
        let key = load_secret_key(path, cfg.private_key_passphrase.as_deref())
            .map_err(|e| CoreError::Transport(format!("load key: {e}")))?;
        if try_publickey(session, cfg, key).await? {
            return Ok(());
        }
    }

    if cfg.use_ssh_agent {
        match AgentClient::connect_env().await {
            Ok(mut agent) => {
                if let Some(binding) = session.agent_session_binding() {
                    let _ = agent.bind_session(binding, false).await;
                }
                let identities = agent
                    .request_identities()
                    .await
                    .map_err(|e| CoreError::Transport(format!("agent identities: {e}")))?;
                for identity in identities {
                    if session
                        .authenticate_publickey_with(
                            &cfg.username,
                            identity.public_key().into_owned(),
                            match session.best_supported_rsa_hash().await {
                                Ok(alg) => alg.flatten(),
                                Err(_) => None,
                            },
                            &mut agent,
                        )
                        .await
                        .map(|r| r.success())
                        .unwrap_or(false)
                    {
                        return Ok(());
                    }
                }
            }
            Err(err) => warn!(?err, "SSH agent unavailable"),
        }
    }

    if let Some(password) = &cfg.password {
        let res = session
            .authenticate_password(&cfg.username, password)
            .await
            .map_err(|e| CoreError::Transport(format!("password auth: {e}")))?;
        if res.success() {
            return Ok(());
        }
        return Err(CoreError::Transport(
            "password authentication failed".into(),
        ));
    }

    Err(CoreError::Transport(
        "no SSH authentication method configured".into(),
    ))
}

async fn try_publickey(
    session: &mut ClientHandle,
    cfg: &wheelterm_core::SshTransportConfig,
    key: russh::keys::PrivateKey,
) -> CoreResult<bool> {
    let res = session
        .authenticate_publickey(
            &cfg.username,
            PrivateKeyWithHashAlg::new(
                Arc::new(key),
                match session.best_supported_rsa_hash().await {
                    Ok(alg) => alg.flatten(),
                    Err(_) => None,
                },
            ),
        )
        .await
        .map_err(|e| CoreError::Transport(format!("pubkey auth: {e}")))?;
    Ok(res.success())
}
