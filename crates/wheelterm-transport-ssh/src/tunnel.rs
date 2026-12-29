//! Local / Remote / Dynamic SOCKS5 tunnel management (russh + fast-socks5).

use fast_socks5::{
    server::{transfer, Socks5ServerProtocol},
    ReplyError, Socks5Command,
};
use parking_lot::RwLock;
use russh::client::Handle;
use russh::Channel;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, info, warn};
use wheelterm_core::{CoreResult, DynamicTunnel, LocalTunnel, RemoteTunnel, TunnelRule};

use crate::handler::WheeltermSshHandler;

pub struct TunnelManager {
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    remote_whitelist: Arc<RwLock<Vec<RemoteTunnel>>>,
    active: Vec<TunnelRule>,
    #[allow(dead_code)]
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl TunnelManager {
    pub fn new(
        handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
        remote_whitelist: Arc<RwLock<Vec<RemoteTunnel>>>,
    ) -> Self {
        Self {
            handle,
            remote_whitelist,
            active: Vec::new(),
            tasks: Vec::new(),
        }
    }

    pub fn plan(&mut self, rules: &[TunnelRule]) -> CoreResult<()> {
        for rule in rules {
            match rule {
                TunnelRule::Remote(remote) => {
                    if remote.bind_host != "127.0.0.1" && remote.bind_host != "localhost" {
                        return Err(wheelterm_core::CoreError::InvalidProfile(
                            "remote forward bind must be loopback".into(),
                        ));
                    }
                }
                TunnelRule::Dynamic(d) => {
                    if d.bind_host != "127.0.0.1" && d.bind_host != "localhost" {
                        return Err(wheelterm_core::CoreError::InvalidProfile(
                            "dynamic forward bind must be loopback".into(),
                        ));
                    }
                }
                TunnelRule::Local(l) => {
                    if l.bind_host != "127.0.0.1" && l.bind_host != "localhost" {
                        return Err(wheelterm_core::CoreError::InvalidProfile(
                            "local forward bind must be loopback".into(),
                        ));
                    }
                }
            }
        }
        self.active = rules.to_vec();
        Ok(())
    }

    pub fn active_rules(&self) -> &[TunnelRule] {
        &self.active
    }

    pub async fn start_all(&mut self) -> CoreResult<()> {
        for rule in self.active.clone() {
            match rule {
                TunnelRule::Local(local) => {
                    let handle = self.handle.clone();
                    let task = tokio::spawn(async move {
                        if let Err(err) = run_local_forward(handle, local).await {
                            warn!(?err, "local forward stopped");
                        }
                    });
                    self.tasks.push(task);
                }
                TunnelRule::Remote(remote) => {
                    self.request_remote_forward(&remote).await?;
                }
                TunnelRule::Dynamic(dynamic) => {
                    let handle = self.handle.clone();
                    let task = tokio::spawn(async move {
                        if let Err(err) = run_dynamic_forward(handle, dynamic).await {
                            warn!(?err, "dynamic forward stopped");
                        }
                    });
                    self.tasks.push(task);
                }
            }
        }
        Ok(())
    }

    async fn request_remote_forward(&mut self, remote: &RemoteTunnel) -> CoreResult<()> {
        let handle = self.handle.lock().await;
        let port = remote.bind_port as u32;
        handle
            .tcpip_forward(&remote.bind_host, port)
            .await
            .map_err(|e| wheelterm_core::CoreError::Transport(format!("tcpip-forward: {e}")))?;
        info!(
            bind = %remote.bind_host,
            port,
            target = %remote.target_host,
            "remote forward registered"
        );
        self.remote_whitelist.write().push(remote.clone());
        Ok(())
    }
}

async fn run_local_forward(
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    local: LocalTunnel,
) -> Result<(), String> {
    let listen_addr: SocketAddr = format!("{}:{}", local.bind_host, local.bind_port)
        .parse()
        .map_err(|e: std::net::AddrParseError| e.to_string())?;
    let listener = TcpListener::bind(listen_addr)
        .await
        .map_err(|e| format!("bind {listen_addr}: {e}"))?;
    info!(%listen_addr, "local forward listening");
    loop {
        let (socket, peer) = listener.accept().await.map_err(|e| e.to_string())?;
        let handle = handle.clone();
        let target_host = local.target_host.clone();
        let target_port = local.target_port;
        tokio::spawn(async move {
            if let Err(err) =
                proxy_local_accept(handle, socket, target_host, target_port, peer).await
            {
                debug!(?err, "local forward accept done");
            }
        });
    }
}

async fn proxy_local_accept(
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    socket: TcpStream,
    target_host: String,
    target_port: u16,
    peer: SocketAddr,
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
    proxy_tcp_channel(socket, channel)
        .await
        .map_err(|e| e.to_string())
}

async fn run_dynamic_forward(
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    dynamic: DynamicTunnel,
) -> Result<(), String> {
    let listen_addr: SocketAddr = format!("{}:{}", dynamic.bind_host, dynamic.bind_port)
        .parse()
        .map_err(|e: std::net::AddrParseError| e.to_string())?;
    let listener = TcpListener::bind(listen_addr)
        .await
        .map_err(|e| format!("socks bind: {e}"))?;
    info!(%listen_addr, "SOCKS5 dynamic forward listening");
    loop {
        let (socket, _) = listener.accept().await.map_err(|e| e.to_string())?;
        let handle = handle.clone();
        tokio::spawn(async move {
            if let Err(err) = serve_socks_connection(handle, socket).await {
                debug!(?err, "socks client disconnected");
            }
        });
    }
}

async fn serve_socks_connection(
    handle: Arc<tokio::sync::Mutex<Handle<WheeltermSshHandler>>>,
    socket: TcpStream,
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
) -> Result<(), std::io::Error> {
    let mut socket = socket;
    let mut stream = channel.into_stream();
    tokio::io::copy_bidirectional(&mut socket, &mut stream).await?;
    Ok(())
}
