//! Local / Remote / Dynamic SOCKS5 tunnel management (russh + fast-socks5).

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use fast_socks5::{
    server::{transfer, Socks5ServerProtocol},
    ReplyError, Socks5Command,
};
use parking_lot::RwLock;
use russh::client::Handle;
use russh::Channel;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};
use wheelterm_core::{
    CoreError, CoreResult, DynamicTunnel, LocalTunnel, RemoteTunnel, TunnelRule, TunnelSnapshot,
};

use crate::handler::{hosts_equiv, RemoteForwardEntry, WheeltermSshHandler};

#[derive(Debug, Default)]
pub struct TunnelStats {
    pub connections: AtomicU64,
    pub bytes_sent: AtomicU64,
    pub bytes_received: AtomicU64,
}

struct ActiveTunnel {
    rule: TunnelRule,
    shutdown: watch::Sender<bool>,
    task: JoinHandle<()>,
    stats: Arc<TunnelStats>,
    remote_listen_port: Option<u16>,
}

pub struct TunnelManager {
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    remote_whitelist: Arc<RwLock<Vec<RemoteForwardEntry>>>,
    active: Vec<ActiveTunnel>,
}

impl TunnelManager {
    pub fn new(
        handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
        remote_whitelist: Arc<RwLock<Vec<RemoteForwardEntry>>>,
    ) -> Self {
        Self {
            handle,
            remote_whitelist,
            active: Vec::new(),
        }
    }

    fn validate_loopback(rule: &TunnelRule) -> CoreResult<()> {
        let host = match rule {
            TunnelRule::Remote(r) => &r.bind_host,
            TunnelRule::Dynamic(d) => &d.bind_host,
            TunnelRule::Local(l) => &l.bind_host,
        };
        if host != "127.0.0.1" && host != "localhost" {
            return Err(CoreError::InvalidProfile(
                "tunnel bind must be loopback (127.0.0.1)".into(),
            ));
        }
        Ok(())
    }

    pub fn list(&self) -> Vec<TunnelSnapshot> {
        self.active
            .iter()
            .map(|entry| TunnelSnapshot {
                rule: entry.rule.clone(),
                active: !entry.task.is_finished(),
                connection_count: entry.stats.connections.load(Ordering::Relaxed),
                bytes_sent: entry.stats.bytes_sent.load(Ordering::Relaxed),
                bytes_received: entry.stats.bytes_received.load(Ordering::Relaxed),
                remote_listen_port: entry.remote_listen_port,
            })
            .collect()
    }

    pub async fn start_rule(&mut self, rule: TunnelRule) -> CoreResult<()> {
        Self::validate_loopback(&rule)?;
        if self.active.iter().any(|t| t.rule == rule) {
            return Ok(());
        }
        self.start_internal(rule).await
    }

    pub async fn start_all(&mut self, rules: &[TunnelRule]) -> CoreResult<()> {
        for rule in rules {
            Self::validate_loopback(rule)?;
        }
        for rule in rules {
            if self.active.iter().any(|t| t.rule == *rule) {
                continue;
            }
            self.start_internal(rule.clone()).await?;
        }
        Ok(())
    }

    async fn start_internal(&mut self, rule: TunnelRule) -> CoreResult<()> {
        let stats = Arc::new(TunnelStats::default());
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        match rule {
            TunnelRule::Local(local) => {
                let handle = self.handle.clone();
                let stats_c = stats.clone();
                let rule = local.clone();
                let task = tokio::spawn(async move {
                    if let Err(err) = run_local_forward(handle, local, stats_c, shutdown_rx).await {
                        warn!(?err, "local forward stopped");
                    }
                });
                self.active.push(ActiveTunnel {
                    rule: TunnelRule::Local(rule),
                    shutdown: shutdown_tx,
                    task,
                    stats,
                    remote_listen_port: None,
                });
            }
            TunnelRule::Remote(remote) => {
                let assigned = self.request_remote_forward(&remote).await?;
                let listen_port = if remote.bind_port == 0 {
                    assigned
                } else {
                    remote.bind_port
                };
                self.remote_whitelist.write().push(RemoteForwardEntry {
                    listen_host: remote.bind_host.clone(),
                    listen_port,
                    target_host: remote.target_host.clone(),
                    target_port: remote.target_port,
                    stats: stats.clone(),
                });
                self.active.push(ActiveTunnel {
                    rule: TunnelRule::Remote(RemoteTunnel {
                        bind_host: remote.bind_host,
                        bind_port: remote.bind_port,
                        target_host: remote.target_host,
                        target_port: remote.target_port,
                    }),
                    shutdown: shutdown_tx,
                    task: tokio::spawn(async {}),
                    stats,
                    remote_listen_port: Some(listen_port),
                });
            }
            TunnelRule::Dynamic(dynamic) => {
                let handle = self.handle.clone();
                let stats_c = stats.clone();
                let rule = dynamic.clone();
                let task = tokio::spawn(async move {
                    if let Err(err) =
                        run_dynamic_forward(handle, dynamic, stats_c, shutdown_rx).await
                    {
                        warn!(?err, "dynamic forward stopped");
                    }
                });
                self.active.push(ActiveTunnel {
                    rule: TunnelRule::Dynamic(rule),
                    shutdown: shutdown_tx,
                    task,
                    stats,
                    remote_listen_port: None,
                });
            }
        }
        Ok(())
    }

    pub async fn close_rule(&mut self, rule: &TunnelRule) -> CoreResult<()> {
        let idx = self
            .active
            .iter()
            .position(|t| &t.rule == rule)
            .ok_or_else(|| CoreError::Transport("tunnel rule not active".into()))?;
        let entry = self.active.remove(idx);
        let _ = entry.shutdown.send(true);
        entry.task.abort();
        if let TunnelRule::Remote(remote) = &rule {
            let listen_port = entry.remote_listen_port.unwrap_or(remote.bind_port);
            self.remote_whitelist.write().retain(|e| {
                !(hosts_equiv(&e.listen_host, &remote.bind_host) && e.listen_port == listen_port)
            });
            let handle = self.handle.lock().await;
            if let Err(err) = handle
                .cancel_tcpip_forward(&remote.bind_host, listen_port as u32)
                .await
            {
                warn!(?err, "cancel_tcpip_forward failed");
            }
        }
        let _ = entry.task.await;
        Ok(())
    }

    pub async fn close_all(&mut self) -> CoreResult<()> {
        let rules: Vec<TunnelRule> = self.active.iter().map(|t| t.rule.clone()).collect();
        for rule in rules {
            let _ = self.close_rule(&rule).await;
        }
        self.remote_whitelist.write().clear();
        Ok(())
    }

    async fn request_remote_forward(&self, remote: &RemoteTunnel) -> CoreResult<u16> {
        let handle = self.handle.lock().await;
        let port = remote.bind_port as u32;
        let assigned = handle
            .tcpip_forward(&remote.bind_host, port)
            .await
            .map_err(|e| CoreError::Transport(format!("tcpip-forward: {e}")))?
            as u16;
        info!(
            bind = %remote.bind_host,
            assigned,
            target = %remote.target_host,
            target_port = remote.target_port,
            "remote forward registered"
        );
        Ok(assigned)
    }
}

async fn run_local_forward(
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    local: LocalTunnel,
    stats: Arc<TunnelStats>,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), String> {
    let listen_addr: SocketAddr = format!("{}:{}", local.bind_host, local.bind_port)
        .parse()
        .map_err(|e: std::net::AddrParseError| e.to_string())?;
    let listener = TcpListener::bind(listen_addr)
        .await
        .map_err(|e| format!("bind {listen_addr}: {e}"))?;
    info!(%listen_addr, "local forward listening");
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    break;
                }
            }
            accept = listener.accept() => {
                let (socket, peer) = accept.map_err(|e| e.to_string())?;
                let handle = handle.clone();
                let target_host = local.target_host.clone();
                let target_port = local.target_port;
                let stats = stats.clone();
                stats.connections.fetch_add(1, Ordering::Relaxed);
                tokio::spawn(async move {
                    if let Err(err) =
                        proxy_local_accept(handle, socket, target_host, target_port, peer, stats).await
                    {
                        debug!(?err, "local forward accept done");
                    }
                });
            }
        }
    }
    Ok(())
}

async fn proxy_local_accept(
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    socket: TcpStream,
    target_host: String,
    target_port: u16,
    peer: SocketAddr,
    stats: Arc<TunnelStats>,
) -> Result<(), String> {
    let channel = {
        let handle = handle.lock().await;
        handle
            .channel_open_direct_tcpip(
                &target_host,
                target_port as u32,
                &peer.ip().to_string(),
                peer.port() as u32,
            )
            .await
            .map_err(|e| format!("direct-tcpip: {e}"))?
    };
    proxy_tcp_channel(socket, channel, Some(stats))
        .await
        .map_err(|e| e.to_string())
}

async fn run_dynamic_forward(
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    dynamic: DynamicTunnel,
    stats: Arc<TunnelStats>,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), String> {
    let listen_addr: SocketAddr = format!("{}:{}", dynamic.bind_host, dynamic.bind_port)
        .parse()
        .map_err(|e: std::net::AddrParseError| e.to_string())?;
    let listener = TcpListener::bind(listen_addr)
        .await
        .map_err(|e| format!("socks bind: {e}"))?;
    info!(%listen_addr, "SOCKS5 dynamic forward listening");
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    break;
                }
            }
            accept = listener.accept() => {
                let (socket, _) = accept.map_err(|e| e.to_string())?;
                let handle = handle.clone();
                let stats = stats.clone();
                stats.connections.fetch_add(1, Ordering::Relaxed);
                tokio::spawn(async move {
                    if let Err(err) = serve_socks_connection(handle, socket, stats).await {
                        debug!(?err, "socks client disconnected");
                    }
                });
            }
        }
    }
    Ok(())
}

async fn serve_socks_connection(
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    socket: TcpStream,
    _stats: Arc<TunnelStats>,
) -> Result<(), fast_socks5::SocksError> {
    let (proto, cmd, target) = Socks5ServerProtocol::accept_no_auth(socket)
        .await?
        .read_command()
        .await?;
    if cmd != Socks5Command::TCPConnect {
        proto.reply_error(&ReplyError::CommandNotSupported).await?;
        return Ok(());
    }
    let (host, port) = match target {
        fast_socks5::util::target_addr::TargetAddr::Ip(addr) => {
            (addr.ip().to_string(), addr.port())
        }
        fast_socks5::util::target_addr::TargetAddr::Domain(domain, port) => (domain, port),
    };
    let channel = handle
        .lock()
        .await
        .channel_open_direct_tcpip(&host, port as u32, "127.0.0.1", 0)
        .await
        .map_err(|_| ReplyError::HostUnreachable)?;
    let mut client_stream = proto.reply_success("127.0.0.1:0".parse().unwrap()).await?;
    let mut ssh_stream = channel.into_stream();
    transfer(&mut client_stream, &mut ssh_stream).await;
    Ok(())
}

async fn proxy_tcp_channel(
    socket: TcpStream,
    channel: Channel<russh::client::Msg>,
    stats: Option<Arc<TunnelStats>>,
) -> Result<(), std::io::Error> {
    let mut socket = socket;
    let mut stream = channel.into_stream();
    let (sent, recv) = tokio::io::copy_bidirectional(&mut socket, &mut stream).await?;
    if let Some(stats) = stats {
        stats.bytes_sent.fetch_add(sent, Ordering::Relaxed);
        stats.bytes_received.fetch_add(recv, Ordering::Relaxed);
    }
    Ok(())
}
