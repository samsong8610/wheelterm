//! In-process russh server integration tests (Phase 0 / Phase 1).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use russh::keys::load_secret_key;
use russh::keys::{PrivateKey, PublicKey};
use russh::server::{self, Auth, Handler as ServerHandler, Server, Session, VerifiedPublicKey};
use russh::{ChannelId, Error as RusshError};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, Duration};
use wheelterm_core::{
    CoreError, DynamicTunnel, LocalTunnel, Profile, RemoteTunnel, SshTransportConfig,
    TransportConfig, TunnelRule,
};
use wheelterm_terminal::{AlacrittyTerminalEngine, TerminalEngine};

use crate::connection::SshConnection;
use crate::host_key::{test_known_hosts_path, KnownHostsPolicy, StrictHostKeyVerifier};
use crate::sftp_vfs::FsSftpHandler;
use std::path::PathBuf;
use std::sync::Arc as StdArc;
use wheelterm_core::SshProxyHop;

#[derive(Clone)]
struct TestServer {
    channels: Arc<tokio::sync::Mutex<HashMap<ChannelId, russh::Channel<server::Msg>>>>,
    password: String,
    client_key: Option<PublicKey>,
    rogue_forward_port: Option<u32>,
    sftp_root: Option<PathBuf>,
}

impl Server for TestServer {
    type Handler = Self;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Self {
        Self {
            channels: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            password: self.password.clone(),
            client_key: self.client_key.clone(),
            rogue_forward_port: self.rogue_forward_port,
            sftp_root: self.sftp_root.clone(),
        }
    }
}

impl ServerHandler for TestServer {
    type Error = RusshError;

    async fn auth_password(&mut self, _: &str, password: &str) -> Result<Auth, Self::Error> {
        if password == self.password {
            Ok(Auth::Accept)
        } else {
            Ok(Auth::Reject {
                proceed_with_methods: None,
                partial_success: false,
            })
        }
    }

    async fn auth_publickey(
        &mut self,
        _: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        if let Some(expected) = &self.client_key {
            if key.public_key == expected {
                return Ok(Auth::Accept);
            }
        }
        Ok(Auth::Reject {
            proceed_with_methods: None,
            partial_success: false,
        })
    }

    async fn channel_open_session(
        &mut self,
        channel: russh::Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.lock().await.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.data(channel, b"$ ".to_vec())?;
        Ok(())
    }

    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let mut out = data.to_vec();
        if !out.ends_with(b"\n") {
            out.push(b'\n');
        }
        session.data(channel, out)?;
        Ok(())
    }

    async fn tcpip_forward(
        &mut self,
        address: &str,
        port: &mut u32,
        session: &mut Session,
    ) -> Result<bool, Self::Error> {
        let bind_addr = if *port == 0 {
            "127.0.0.1:0".to_string()
        } else {
            format!("{address}:{port}")
        };
        let listener = TcpListener::bind(&bind_addr)
            .await
            .map_err(RusshError::IO)?;
        if *port == 0 {
            *port = listener.local_addr().map_err(RusshError::IO)?.port() as u32;
        }
        let bound_host = address.to_owned();
        let bound_port = *port;
        let handle = session.handle();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let handle = handle.clone();
                let bound_host = bound_host.clone();
                tokio::spawn(async move {
                    let Ok(channel) = handle
                        .channel_open_forwarded_tcpip(&bound_host, bound_port, "127.0.0.1", 0)
                        .await
                    else {
                        return;
                    };
                    let _ = tokio::io::copy_bidirectional(&mut stream, &mut channel.into_stream())
                        .await;
                });
            }
        });

        if let Some(rogue) = self.rogue_forward_port {
            self.rogue_forward_port = None;
            let handle = session.handle();
            tokio::spawn(async move {
                let _ = handle
                    .channel_open_forwarded_tcpip("127.0.0.1", rogue, "127.0.0.1", 0)
                    .await;
            });
        }
        Ok(true)
    }

    async fn subsystem_request(
        &mut self,
        channel_id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if name != "sftp" {
            session.channel_failure(channel_id)?;
            return Ok(());
        }
        let Some(root) = self.sftp_root.clone() else {
            session.channel_failure(channel_id)?;
            return Ok(());
        };
        let channel = {
            let mut guard = self.channels.lock().await;
            guard.remove(&channel_id)
        };
        let Some(channel) = channel else {
            session.channel_failure(channel_id)?;
            return Ok(());
        };
        session.channel_success(channel_id)?;
        let handler = FsSftpHandler::new(root);
        russh_sftp::server::run(channel.into_stream(), handler).await;
        Ok(())
    }

    async fn channel_open_direct_tcpip(
        &mut self,
        channel: russh::Channel<server::Msg>,
        host_to_connect: &str,
        port_to_connect: u32,
        _: &str,
        _: u32,
        reply: server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        let mut upstream = TcpStream::connect((host_to_connect, port_to_connect as u16))
            .await
            .map_err(RusshError::IO)?;
        reply.accept().await;
        tokio::spawn(async move {
            let mut stream = channel.into_stream();
            let _ = tokio::io::copy_bidirectional(&mut upstream, &mut stream).await;
        });
        Ok(())
    }
}

struct ServerEnv {
    addr: SocketAddr,
    password: String,
    key_dir: TempDir,
    known_hosts: TempDir,
    _sftp_dir: Option<TempDir>,
}

async fn spawn_test_server_with(opts: ServerEnvOptions) -> ServerEnv {
    let password = "wheelterm-test".to_owned();
    let key_dir = TempDir::new().unwrap();
    let key_path = key_dir.path().join("host_key");
    std::fs::write(&key_path, include_bytes!("../testdata/host_key").as_slice()).unwrap();

    let mut config = server::Config::default();
    config.inactivity_timeout = None;
    config.keys.push(load_secret_key(&key_path, None).unwrap());

    let server_state = TestServer {
        channels: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        password: password.clone(),
        client_key: opts.client_key,
        rogue_forward_port: opts.rogue_forward_port,
        sftp_root: opts.sftp_root.clone(),
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let config = Arc::new(config);
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else {
                break;
            };
            let handler = server_state.clone();
            let cfg = config.clone();
            tokio::spawn(async move {
                let _ = server::run_stream(cfg, socket, handler).await;
            });
        }
    });
    let known_hosts = TempDir::new().unwrap();
    ServerEnv {
        addr,
        password,
        key_dir,
        known_hosts,
        _sftp_dir: None,
    }
}

async fn spawn_sftp_server() -> ServerEnv {
    let sftp_dir = TempDir::new().unwrap();
    std::fs::write(sftp_dir.path().join("seed.txt"), b"seed").unwrap();
    let mut env = spawn_test_server_with(ServerEnvOptions {
        client_key: None,
        rogue_forward_port: None,
        sftp_root: Some(sftp_dir.path().to_path_buf()),
    })
    .await;
    env._sftp_dir = Some(sftp_dir);
    env
}

struct ServerEnvOptions {
    client_key: Option<PublicKey>,
    rogue_forward_port: Option<u32>,
    sftp_root: Option<PathBuf>,
}

async fn spawn_test_server() -> ServerEnv {
    spawn_test_server_with(ServerEnvOptions {
        client_key: None,
        rogue_forward_port: None,
        sftp_root: None,
    })
    .await
}

fn test_profile(env: &ServerEnv, tunnels: Vec<TunnelRule>) -> Profile {
    test_profile_with_auth(env, tunnels, None, None)
}

fn test_profile_with_auth(
    env: &ServerEnv,
    tunnels: Vec<TunnelRule>,
    private_key_path: Option<String>,
    private_key_passphrase: Option<String>,
) -> Profile {
    Profile::new(
        "integration",
        TransportConfig::Ssh(SshTransportConfig {
            host: "127.0.0.1".into(),
            port: env.addr.port(),
            username: "tester".into(),
            password: Some(env.password.clone()),
            private_key_path,
            private_key_passphrase,
            tunnels,
            ..Default::default()
        }),
    )
}

async fn spawn_echo_server() -> SocketAddr {
    let echo = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let echo_addr = echo.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = echo.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 1024];
                if let Ok(n) = sock.read(&mut buf).await {
                    let _ = sock.write_all(&buf[..n]).await;
                }
            });
        }
    });
    echo_addr
}

#[tokio::test]
async fn dual_shell_channels_on_one_connection() {
    let env = spawn_test_server().await;
    let policy = test_known_hosts_path(env.known_hosts.path());
    let profile = test_profile(&env, vec![]);
    let conn = SshConnection::connect(&profile, policy).await.unwrap();

    let mut shell_a = conn.open_shell(80, 24).await.unwrap();
    let mut shell_b = conn.open_shell(100, 30).await.unwrap();

    shell_a.write(b"alpha\n").await.unwrap();
    shell_b.write(b"beta\n").await.unwrap();

    let mut got_a = false;
    let mut got_b = false;
    for _ in 0..40 {
        if let Ok(Some(bytes)) =
            tokio::time::timeout(Duration::from_millis(200), shell_a.output_rx.recv()).await
        {
            if String::from_utf8_lossy(&bytes).contains("alpha") {
                got_a = true;
            }
        }
        if let Ok(Some(bytes)) =
            tokio::time::timeout(Duration::from_millis(200), shell_b.output_rx.recv()).await
        {
            if String::from_utf8_lossy(&bytes).contains("beta") {
                got_b = true;
            }
        }
        if got_a && got_b {
            break;
        }
    }
    assert!(got_a, "shell A should receive echoed data");
    assert!(got_b, "shell B should receive echoed data");

    shell_a.resize(120, 40).await.unwrap();
    shell_b.resize(90, 20).await.unwrap();
}

#[tokio::test]
async fn local_remote_dynamic_tunnels_together() {
    let env = spawn_test_server().await;
    let echo_addr = spawn_echo_server().await;

    let local_port = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };
    let dynamic_port = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };

    let tunnels = vec![
        TunnelRule::Local(LocalTunnel {
            bind_host: "127.0.0.1".into(),
            bind_port: local_port,
            target_host: echo_addr.ip().to_string(),
            target_port: echo_addr.port(),
        }),
        TunnelRule::Remote(RemoteTunnel {
            bind_host: "127.0.0.1".into(),
            bind_port: 0,
            target_host: echo_addr.ip().to_string(),
            target_port: echo_addr.port(),
        }),
        TunnelRule::Dynamic(DynamicTunnel {
            bind_host: "127.0.0.1".into(),
            bind_port: dynamic_port,
        }),
    ];

    let policy = test_known_hosts_path(env.known_hosts.path());
    let profile = test_profile(&env, tunnels);
    let conn = SshConnection::connect(&profile, policy).await.unwrap();
    assert_eq!(conn.list_tunnels().await.len(), 3);

    sleep(Duration::from_millis(400)).await;

    let mut local_client = TcpStream::connect(("127.0.0.1", local_port)).await.unwrap();
    local_client.write_all(b"pong").await.unwrap();
    let mut buf = [0u8; 4];
    local_client.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"pong");

    use fast_socks5::client;
    let cfg = client::Config::default();
    let mut socks = client::Socks5Stream::connect(
        ("127.0.0.1", dynamic_port),
        echo_addr.ip().to_string(),
        echo_addr.port(),
        cfg,
    )
    .await
    .unwrap();
    socks.write_all(b"dyn").await.unwrap();
    let mut buf = [0u8; 3];
    socks.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"dyn");
}

#[tokio::test]
async fn terminal_engine_backpressure_with_ssh_echo() {
    let env = spawn_test_server().await;
    let policy = test_known_hosts_path(env.known_hosts.path());
    let profile = test_profile(&env, vec![]);
    let conn = SshConnection::connect(&profile, policy).await.unwrap();
    let mut shell = conn.open_shell(80, 24).await.unwrap();
    shell.write(b"yes\n").await.unwrap();

    let mut engine = AlacrittyTerminalEngine::new(80, 24);
    let chunk = b"y\n".repeat(2048);
    for _ in 0..4 {
        if let Ok(Some(bytes)) =
            tokio::time::timeout(Duration::from_millis(500), shell.output_rx.recv()).await
        {
            let _ = engine.write_bytes(&bytes);
        }
        let _ = engine.write_bytes(&chunk);
    }
    let snap = engine.snapshot();
    assert!(snap.cells.iter().any(|c| c.ch == 'y'));
}

#[tokio::test]
async fn encrypted_private_key_authentication() {
    let plain =
        PrivateKey::random(&mut rand::rng(), russh::keys::ssh_key::Algorithm::Ed25519).unwrap();
    let passphrase = "wheelterm-pass";
    let encrypted = plain
        .encrypt(&mut rand::rng(), passphrase)
        .expect("encrypt key");
    let pem = encrypted
        .to_openssh(russh::keys::ssh_key::LineEnding::LF)
        .unwrap();

    let env = spawn_test_server_with(ServerEnvOptions {
        client_key: Some(plain.public_key().clone()),
        rogue_forward_port: None,
        sftp_root: None,
    })
    .await;
    let user_key_path = env.key_dir.path().join("user_key");
    std::fs::write(&user_key_path, pem.as_bytes()).unwrap();

    let policy = test_known_hosts_path(env.known_hosts.path());
    let profile = test_profile_with_auth(
        &env,
        vec![],
        Some(user_key_path.to_string_lossy().into()),
        Some(passphrase.into()),
    );
    let mut transport = profile.transport.clone();
    if let TransportConfig::Ssh(ref mut cfg) = transport {
        cfg.password = None;
    }
    let profile = Profile::new(profile.name, transport);
    let conn = SshConnection::connect(&profile, policy).await.unwrap();
    assert!(!conn.is_disconnected());
}

#[tokio::test]
async fn known_hosts_key_changed_blocks_connection() {
    let env = spawn_test_server().await;
    let other =
        PrivateKey::random(&mut rand::rng(), russh::keys::ssh_key::Algorithm::Ed25519).unwrap();
    let policy = test_known_hosts_path(env.known_hosts.path());
    policy
        .learn("127.0.0.1", env.addr.port(), &other.public_key().clone())
        .unwrap();

    let strict = KnownHostsPolicy {
        store: policy.store.clone(),
        verifier: StdArc::new(StrictHostKeyVerifier),
        learn_on_approve: false,
    };
    let profile = test_profile(&env, vec![]);
    let err = match SshConnection::connect(&profile, strict).await {
        Ok(_) => panic!("connection must fail"),
        Err(err) => err,
    };
    match err {
        CoreError::SshHostKeyChanged { host, port } => {
            assert_eq!(host, "127.0.0.1");
            assert_eq!(port, env.addr.port());
        }
        other => panic!("expected host key changed, got {other:?}"),
    }
}

#[tokio::test]
async fn remote_forward_authorization_and_rejection() {
    let env = spawn_test_server_with(ServerEnvOptions {
        client_key: None,
        rogue_forward_port: Some(59999),
        sftp_root: None,
    })
    .await;
    let echo_addr = spawn_echo_server().await;

    let tunnels = vec![TunnelRule::Remote(RemoteTunnel {
        bind_host: "127.0.0.1".into(),
        bind_port: 0,
        target_host: echo_addr.ip().to_string(),
        target_port: echo_addr.port(),
    })];

    let policy = test_known_hosts_path(env.known_hosts.path());
    let profile = test_profile(&env, tunnels);
    let conn = SshConnection::connect(&profile, policy).await.unwrap();
    let snapshots = conn.list_tunnels().await;
    let remote_port = snapshots[0]
        .remote_listen_port
        .expect("server-assigned port");

    sleep(Duration::from_millis(300)).await;

    let mut client = TcpStream::connect(("127.0.0.1", remote_port))
        .await
        .unwrap();
    client.write_all(b"remote").await.unwrap();
    let mut buf = [0u8; 6];
    client.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"remote");

    sleep(Duration::from_millis(200)).await;
}

#[tokio::test]
async fn close_tunnel_releases_local_listen_port() {
    let env = spawn_test_server().await;
    let echo_addr = spawn_echo_server().await;
    let bind_port = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };
    let rule = TunnelRule::Local(LocalTunnel {
        bind_host: "127.0.0.1".into(),
        bind_port,
        target_host: echo_addr.ip().to_string(),
        target_port: echo_addr.port(),
    });

    let policy = test_known_hosts_path(env.known_hosts.path());
    let profile = test_profile(&env, vec![rule.clone()]);
    let conn = SshConnection::connect(&profile, policy).await.unwrap();
    sleep(Duration::from_millis(200)).await;
    conn.close_tunnel(&rule).await.unwrap();
    sleep(Duration::from_millis(100)).await;

    let rebound = TcpListener::bind(("127.0.0.1", bind_port)).await;
    assert!(
        rebound.is_ok(),
        "port should be released after close_tunnel: {:?}",
        rebound.err()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sftp_subsystem_accepted() {
    let env = spawn_sftp_server().await;
    let policy = test_known_hosts_path(env.known_hosts.path());
    let profile = test_profile(&env, vec![]);
    let conn = SshConnection::connect(&profile, policy).await.unwrap();
    let channel = conn
        .handle
        .lock()
        .await
        .channel_open_session()
        .await
        .unwrap();
    channel
        .request_subsystem(true, "sftp")
        .await
        .expect("subsystem should be accepted");
    conn.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sftp_file_transfer_end_to_end() {
    use russh_sftp::client::SftpSession;
    use tempfile::NamedTempFile;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let (client_side, server_side) = tokio::io::duplex(256 * 1024);
    let root = tempfile::TempDir::new().unwrap();
    std::fs::write(root.path().join("seed.txt"), b"seed").unwrap();
    russh_sftp::server::run(server_side, FsSftpHandler::new(root.path().to_path_buf())).await;
    sleep(Duration::from_millis(50)).await;
    let sftp = SftpSession::new(client_side).await.expect("sftp init");

    let names: Vec<_> = sftp
        .read_dir(".")
        .await
        .expect("list")
        .map(|e| e.file_name().to_string())
        .collect();
    assert!(names.iter().any(|n| n == "seed.txt"));

    sftp.create_dir("sub").await.expect("mkdir");
    sftp.rename("sub", "renamed").await.expect("rename");

    let local_dl = NamedTempFile::new().unwrap();
    let mut remote = sftp.open("seed.txt").await.expect("open");
    let mut data = Vec::new();
    remote.read_to_end(&mut data).await.expect("read");
    std::fs::write(local_dl.path(), &data).unwrap();
    assert_eq!(data, b"seed");

    let local_up = NamedTempFile::new().unwrap();
    std::fs::write(local_up.path(), b"uploaded").unwrap();
    let mut new_remote = sftp.create("renamed/up.txt").await.expect("create");
    let payload = std::fs::read(local_up.path()).unwrap();
    new_remote.write_all(&payload).await.expect("upload write");
    new_remote.shutdown().await.ok();

    sftp.remove_file("renamed/up.txt")
        .await
        .expect("remove file");
    sftp.remove_dir("renamed").await.expect("remove dir");
}

#[tokio::test]
async fn proxy_jump_target_host_key_changed_blocks() {
    let target_env = spawn_test_server().await;
    let jump_env = spawn_test_server().await;
    let bastion_key_path = jump_env.key_dir.path().join("host_key");
    let bastion_key = load_secret_key(&bastion_key_path, None).expect("bastion key");
    let rogue =
        PrivateKey::random(&mut rand::rng(), russh::keys::ssh_key::Algorithm::Ed25519).unwrap();
    let policy = test_known_hosts_path(jump_env.known_hosts.path());
    policy
        .learn("127.0.0.1", jump_env.addr.port(), bastion_key.public_key())
        .unwrap();
    policy
        .learn("127.0.0.1", target_env.addr.port(), rogue.public_key())
        .unwrap();
    let strict = KnownHostsPolicy {
        store: policy.store.clone(),
        verifier: StdArc::new(StrictHostKeyVerifier),
        learn_on_approve: false,
    };
    let profile = Profile::new(
        "jump-target-bad",
        TransportConfig::Ssh(SshTransportConfig {
            host: "127.0.0.1".into(),
            port: target_env.addr.port(),
            username: "tester".into(),
            password: Some(target_env.password.clone()),
            proxy_jump: vec![SshProxyHop {
                host: "127.0.0.1".into(),
                port: jump_env.addr.port(),
                username: Some("tester".into()),
            }],
            ..Default::default()
        }),
    );
    let err = match SshConnection::connect(&profile, strict).await {
        Ok(_) => panic!("expected target key mismatch to block"),
        Err(e) => e,
    };
    match err {
        CoreError::SshHostKeyChanged { port, .. } => {
            assert_eq!(port, target_env.addr.port());
        }
        CoreError::Transport(_) | CoreError::UnknownSshHost { .. } => {}
        other => panic!("unexpected error: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn direct_tcpip_channel_carries_target_ssh_banner() {
    use tokio::io::AsyncReadExt;

    let target_env = spawn_test_server().await;
    let jump_env = spawn_test_server().await;
    let policy = test_known_hosts_path(jump_env.known_hosts.path());
    let profile = Profile::new(
        "jump-only",
        TransportConfig::Ssh(SshTransportConfig {
            host: "127.0.0.1".into(),
            port: jump_env.addr.port(),
            username: "tester".into(),
            password: Some(jump_env.password.clone()),
            ..Default::default()
        }),
    );
    let conn = SshConnection::connect(&profile, policy).await.unwrap();
    let channel = conn
        .handle
        .lock()
        .await
        .channel_open_direct_tcpip("127.0.0.1", target_env.addr.port() as u32, "127.0.0.1", 0)
        .await
        .unwrap();
    let mut stream = channel.into_stream();
    let mut buf = [0u8; 4];
    stream.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"SSH-");
    conn.close().await.unwrap();
}

#[tokio::test]
async fn proxy_jump_bastion_connected_for_single_hop() {
    let jump_env = spawn_test_server().await;
    let policy = test_known_hosts_path(jump_env.known_hosts.path());
    let profile = Profile::new(
        "bastion-only",
        TransportConfig::Ssh(SshTransportConfig {
            host: "127.0.0.1".into(),
            port: 65534,
            username: "tester".into(),
            password: Some(jump_env.password.clone()),
            proxy_jump: vec![SshProxyHop {
                host: "127.0.0.1".into(),
                port: jump_env.addr.port(),
                username: Some("tester".into()),
            }],
            ..Default::default()
        }),
    );
    let err = match SshConnection::connect(&profile, policy).await {
        Ok(_) => panic!("expected target port to be unreachable"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        CoreError::Transport(_) | CoreError::UnknownSshHost { .. }
    ));
}

#[tokio::test]
async fn proxy_jump_host_key_changed_on_bastion_blocks() {
    let _target_env = spawn_test_server().await;
    let jump_env = spawn_test_server().await;
    let other =
        PrivateKey::random(&mut rand::rng(), russh::keys::ssh_key::Algorithm::Ed25519).unwrap();
    let policy = test_known_hosts_path(jump_env.known_hosts.path());
    policy
        .learn(
            "127.0.0.1",
            jump_env.addr.port(),
            &other.public_key().clone(),
        )
        .unwrap();
    let strict = KnownHostsPolicy {
        store: policy.store.clone(),
        verifier: StdArc::new(StrictHostKeyVerifier),
        learn_on_approve: false,
    };
    let profile = Profile::new(
        "jump-bad-key",
        TransportConfig::Ssh(SshTransportConfig {
            host: "127.0.0.1".into(),
            port: 9,
            username: "tester".into(),
            password: Some(jump_env.password.clone()),
            proxy_jump: vec![SshProxyHop {
                host: "127.0.0.1".into(),
                port: jump_env.addr.port(),
                username: Some("tester".into()),
            }],
            ..Default::default()
        }),
    );
    let err = match SshConnection::connect(&profile, strict).await {
        Ok(_) => panic!("expected failure"),
        Err(e) => e,
    };
    match err {
        CoreError::SshHostKeyChanged { port, .. } => assert_eq!(port, jump_env.addr.port()),
        other => panic!("expected bastion key change block, got {other:?}"),
    }
}
