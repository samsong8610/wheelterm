//! SSH connection lifecycle and multiplexing.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::RwLock;
use russh::client::{self, connect, Config};
use russh::keys::{load_secret_key, PrivateKeyWithHashAlg};
use tokio::sync::{mpsc, Mutex};
use wheelterm_core::{CoreError, CoreResult, Profile, RemoteTunnel, TransportConfig, TunnelRule};

use crate::handler::{pump_channel, WheeltermSshHandler};
use crate::host_key::KnownHostsPolicy;
use crate::tunnel::TunnelManager;

type ClientHandle = client::Handle<WheeltermSshHandler>;

pub struct SshConnection {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub(crate) handle: Arc<Mutex<ClientHandle>>,
    tunnels: Arc<parking_lot::Mutex<TunnelManager>>,
    pub(crate) remote_whitelist: Arc<RwLock<Vec<RemoteTunnel>>>,
}

pub struct SshShellSession {
    pub id: uuid::Uuid,
    write_tx: mpsc::Sender<Vec<u8>>,
    pub output_rx: mpsc::Receiver<Vec<u8>>,
    resize_tx: mpsc::Sender<(u16, u16)>,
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

        let remote_rules: Vec<RemoteTunnel> = cfg
            .tunnels
            .iter()
            .filter_map(|rule| match rule {
                TunnelRule::Remote(r) => Some(r.clone()),
                _ => None,
            })
            .collect();
        let remote_whitelist = Arc::new(RwLock::new(remote_rules));

        let handler = WheeltermSshHandler {
            host: cfg.host.clone(),
            port: cfg.port,
            policy,
            remote_whitelist: remote_whitelist.clone(),
        };

        let mut config = Config::default();
        config.inactivity_timeout = Some(Duration::from_secs(300));
        let config = Arc::new(config);
        let addr = format!("{}:{}", cfg.host, cfg.port);
        let mut session = connect(config, &addr, handler)
            .await
            .map_err(|e| CoreError::Transport(format!("ssh connect: {e}")))?;

        authenticate(&mut session, cfg).await?;

        let handle = Arc::new(Mutex::new(session));
        let mut tunnel_mgr = TunnelManager::new(handle.clone(), remote_whitelist.clone());
        tunnel_mgr.plan(&cfg.tunnels)?;
        tunnel_mgr.start_all().await?;

        Ok(Self {
            host: cfg.host.clone(),
            port: cfg.port,
            username: cfg.username.clone(),
            handle,
            tunnels: Arc::new(parking_lot::Mutex::new(tunnel_mgr)),
            remote_whitelist,
        })
    }

    pub async fn open_shell(&self, cols: u16, rows: u16) -> CoreResult<SshShellSession> {
        let handle = self.handle.lock().await;
        let channel = handle
            .channel_open_session()
            .await
            .map_err(|e| CoreError::Transport(format!("open shell: {e}")))?;

        channel
            .request_pty(false, "xterm-256color", cols as u32, rows as u32, 0, 0, &[])
            .await
            .map_err(|e| CoreError::Transport(format!("pty: {e}")))?;
        channel
            .request_shell(true)
            .await
            .map_err(|e| CoreError::Transport(format!("shell: {e}")))?;

        let (output_tx, output_rx) = mpsc::channel(512);
        let (write_tx, mut write_rx) = mpsc::channel::<Vec<u8>>(256);
        let (resize_tx, mut resize_rx) = mpsc::channel::<(u16, u16)>(8);

        let (read_half, write_half) = channel.split();
        let write_half = Arc::new(Mutex::new(write_half));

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
        });

        tokio::spawn(async move {
            pump_channel(read_half, output_tx).await;
        });

        Ok(SshShellSession {
            id: uuid::Uuid::new_v4(),
            write_tx,
            output_rx,
            resize_tx,
        })
    }

    pub fn active_tunnel_rules(&self) -> CoreResult<Vec<TunnelRule>> {
        let guard = self.tunnels.lock();
        Ok(guard.active_rules().to_vec())
    }
}

impl SshShellSession {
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
        if res.success() {
            return Ok(());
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
