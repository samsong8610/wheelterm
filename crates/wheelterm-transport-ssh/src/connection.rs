//! SSH connection lifecycle and multiplexing.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::RwLock;
use russh::client::{self, connect_stream, Config};
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::{load_secret_key, PrivateKeyWithHashAlg};
use tokio::sync::{mpsc, Mutex};
use tokio::task::AbortHandle;
use tracing::warn;
use wheelterm_core::{
    CoreError, CoreResult, Profile, SshProxyHop, SshTransportConfig, TransportConfig, TunnelRule,
    TunnelSnapshot,
};

use crate::handler::{RemoteForwardEntry, WheeltermSshHandler};
use crate::host_key::{KnownHostVerdict, KnownHostsPolicy};
use crate::tunnel::TunnelManager;

type ClientHandle = client::Handle<WheeltermSshHandler>;

type DynAgentClient = AgentClient<Box<dyn AgentStream + Send + Unpin + 'static>>;

const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);

/// Connect to the platform SSH agent (Unix socket, Windows named pipe, or Pageant).
async fn connect_ssh_agent() -> Result<DynAgentClient, CoreError> {
    #[cfg(unix)]
    {
        AgentClient::connect_env()
            .await
            .map(|client| client.dynamic())
            .map_err(|err| CoreError::Auth(format!("SSH agent unavailable: {err}")))
    }
    #[cfg(windows)]
    {
        const OPENSSH_PIPE: &str = r"\\.\pipe\openssh-ssh-agent";
        let pipe_result = AgentClient::connect_named_pipe(OPENSSH_PIPE).await;
        if let Ok(client) = pipe_result {
            return Ok(client.dynamic());
        }
        let pipe_err = pipe_result.unwrap_err();
        match AgentClient::connect_pageant().await {
            Ok(client) => Ok(client.dynamic()),
            Err(pageant_err) => Err(CoreError::Auth(format!(
                "SSH agent unavailable (tried OpenSSH pipe `{OPENSSH_PIPE}`: {pipe_err}; Pageant: {pageant_err})"
            ))),
        }
    }
}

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
    /// Bastion sessions kept alive while the target session is open.
    pub(crate) jump_handles: Arc<Mutex<Vec<Arc<Mutex<ClientHandle>>>>>,
    pub(crate) jump_tunnels: Arc<Mutex<Vec<TunnelManager>>>,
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
        let mut jump_handles: Vec<Arc<Mutex<ClientHandle>>> = Vec::new();
        let jump_tunnels: Arc<Mutex<Vec<TunnelManager>>> = Arc::new(Mutex::new(Vec::new()));
        let mut upstream: Option<Arc<Mutex<ClientHandle>>> = None;

        for hop in &cfg.proxy_jump {
            if hop.host.trim().is_empty() {
                return Err(CoreError::InvalidProfile("proxy jump host required".into()));
            }
            let hop_cfg = hop_transport_config(hop, cfg);
            let handle = if let Some(parent) = upstream {
                connect_via_jump_tunnel(
                    parent,
                    &hop_cfg,
                    policy.clone(),
                    remote_whitelist.clone(),
                    jump_tunnels.clone(),
                )
                .await?
            } else {
                connect_direct(&hop_cfg, policy.clone(), remote_whitelist.clone()).await?
            };
            upstream = Some(handle.clone());
            jump_handles.push(handle);
        }

        let mut target_cfg = cfg.clone();
        target_cfg.proxy_jump.clear();
        let handle = if let Some(parent) = upstream {
            connect_via_jump_tunnel(
                parent,
                &target_cfg,
                policy,
                remote_whitelist.clone(),
                jump_tunnels.clone(),
            )
            .await?
        } else {
            connect_direct(&target_cfg, policy, remote_whitelist.clone()).await?
        };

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
            jump_handles: Arc::new(Mutex::new(jump_handles)),
            jump_tunnels,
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
        for mut mgr in self.jump_tunnels.lock().await.drain(..) {
            let _ = mgr.close_all().await;
        }
        for jump in self.jump_handles.lock().await.drain(..).rev() {
            let _ = jump
                .lock()
                .await
                .disconnect(russh::Disconnect::ByApplication, "", "")
                .await;
        }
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
        match connect_ssh_agent().await {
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

fn hop_transport_config(hop: &SshProxyHop, base: &SshTransportConfig) -> SshTransportConfig {
    SshTransportConfig {
        host: hop.host.clone(),
        port: hop.port,
        username: hop
            .username
            .clone()
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| base.username.clone()),
        password: base.password.clone(),
        password_secret_ref: base.password_secret_ref.clone(),
        private_key_path: base.private_key_path.clone(),
        private_key_passphrase: base.private_key_passphrase.clone(),
        private_key_passphrase_secret_ref: base.private_key_passphrase_secret_ref.clone(),
        tunnels: Vec::new(),
        strict_host_key_checking: base.strict_host_key_checking,
        agent_forwarding: false,
        use_ssh_agent: base.use_ssh_agent,
        proxy_jump: Vec::new(),
    }
}

async fn connect_direct(
    cfg: &SshTransportConfig,
    policy: KnownHostsPolicy,
    remote_whitelist: Arc<RwLock<Vec<RemoteForwardEntry>>>,
) -> CoreResult<Arc<Mutex<ClientHandle>>> {
    connect_direct_to(&cfg.host, cfg.port, cfg, policy, remote_whitelist).await
}

async fn connect_via_jump_tunnel(
    upstream: Arc<Mutex<ClientHandle>>,
    cfg: &SshTransportConfig,
    policy: KnownHostsPolicy,
    remote_whitelist: Arc<RwLock<Vec<RemoteForwardEntry>>>,
    _jump_tunnels: Arc<Mutex<Vec<TunnelManager>>>,
) -> CoreResult<Arc<Mutex<ClientHandle>>> {
    let channel = {
        let handle = upstream.lock().await;
        handle
            .channel_open_direct_tcpip(&cfg.host, cfg.port as u32, "127.0.0.1", 0)
            .await
            .map_err(|e| CoreError::Transport(format!("proxy jump direct-tcpip: {e}")))?
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    let stream = channel.into_stream();
    connect_direct_over_stream(stream, cfg, policy, remote_whitelist).await
}

async fn connect_direct_to(
    tcp_host: &str,
    tcp_port: u16,
    cfg: &SshTransportConfig,
    policy: KnownHostsPolicy,
    remote_whitelist: Arc<RwLock<Vec<RemoteForwardEntry>>>,
) -> CoreResult<Arc<Mutex<ClientHandle>>> {
    let addr = format!("{tcp_host}:{tcp_port}");
    let stream = tokio::net::TcpStream::connect(&addr)
        .await
        .map_err(|e| CoreError::Transport(format!("tcp connect {addr}: {e}")))?;
    connect_direct_over_stream(stream, cfg, policy, remote_whitelist).await
}

async fn connect_direct_over_stream<S>(
    stream: S,
    cfg: &SshTransportConfig,
    policy: KnownHostsPolicy,
    remote_whitelist: Arc<RwLock<Vec<RemoteForwardEntry>>>,
) -> CoreResult<Arc<Mutex<ClientHandle>>>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let disconnected = Arc::new(AtomicBool::new(false));
    let last_verdict = Arc::new(RwLock::new(None));
    let handler = WheeltermSshHandler {
        host: cfg.host.clone(),
        port: cfg.port,
        policy,
        remote_whitelist,
        last_verdict: last_verdict.clone(),
        disconnected: disconnected.clone(),
    };
    let mut config = Config::default();
    config.inactivity_timeout = Some(Duration::from_secs(300));
    config.keepalive_interval = Some(KEEPALIVE_INTERVAL);
    let config = Arc::new(config);
    let handler_for_error = handler.clone();
    let mut session = connect_stream(config, stream, handler)
        .await
        .map_err(|e| map_connect_error(&handler_for_error, &cfg.host, cfg.port, e))?;
    authenticate(&mut session, cfg).await?;
    Ok(Arc::new(Mutex::new(session)))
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
