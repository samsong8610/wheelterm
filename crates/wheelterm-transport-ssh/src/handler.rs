use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::RwLock;
use russh::client::{self, ChannelOpenHandle, Handler, Msg};
use russh::keys::PublicKeyOrCertificate;
use russh::Channel;
use russh::Error as RusshError;
use russh::{ChannelMsg, ChannelOpenFailure, ChannelReadHalf};
use tokio::net::TcpStream;
use tracing::{debug, warn};

use crate::host_key::{KnownHostVerdict, KnownHostsPolicy};
use crate::tunnel::TunnelStats;

/// Active remote (`-R`) forward registered on the SSH session.
#[derive(Debug, Clone)]
pub struct RemoteForwardEntry {
    pub listen_host: String,
    pub listen_port: u16,
    pub target_host: String,
    pub target_port: u16,
    pub stats: Arc<TunnelStats>,
}

pub fn hosts_equiv(a: &str, b: &str) -> bool {
    a == b || (a == "127.0.0.1" && b == "localhost") || (a == "localhost" && b == "127.0.0.1")
}

#[derive(Clone)]
pub struct WheeltermSshHandler {
    pub host: String,
    pub port: u16,
    pub policy: KnownHostsPolicy,
    pub remote_whitelist: Arc<RwLock<Vec<RemoteForwardEntry>>>,
    pub last_verdict: Arc<RwLock<Option<KnownHostVerdict>>>,
    pub disconnected: Arc<AtomicBool>,
}

impl Handler for WheeltermSshHandler {
    type Error = RusshError;

    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let public = key.public_key();
        let verdict = self.policy.inspect(&self.host, self.port, &public);
        match &verdict {
            Ok(v) => *self.last_verdict.write() = Some(v.clone()),
            Err(_) => *self.last_verdict.write() = None,
        }
        Ok(self
            .policy
            .check(&self.host, self.port, &public)
            .unwrap_or(false))
    }

    async fn disconnected(
        &mut self,
        _: russh::client::DisconnectReason<Self::Error>,
    ) -> Result<(), Self::Error> {
        self.disconnected.store(true, Ordering::Release);
        Ok(())
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<Msg>,
        connected_address: &str,
        connected_port: u32,
        _: &str,
        _: u32,
        reply: ChannelOpenHandle,
        _: &mut client::Session,
    ) -> Result<(), Self::Error> {
        let rule = self
            .remote_whitelist
            .read()
            .iter()
            .find(|rule| {
                hosts_equiv(&rule.listen_host, connected_address)
                    && rule.listen_port == connected_port as u16
            })
            .cloned();
        let Some(rule) = rule else {
            warn!(
                %connected_address,
                connected_port,
                "rejected remote forward channel — not in whitelist"
            );
            reply
                .reject(ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        };
        reply.accept().await;
        let target = format!("{}:{}", rule.target_host, rule.target_port);
        let stats = rule.stats.clone();
        stats.connections.fetch_add(1, Ordering::Relaxed);
        tokio::spawn(async move {
            if let Err(err) = proxy_forwarded_channel(channel, &target, Some(stats)).await {
                debug!(?err, "remote forward proxy ended");
            }
        });
        Ok(())
    }
}

async fn proxy_forwarded_channel(
    channel: Channel<Msg>,
    target_addr: &str,
    stats: Option<Arc<TunnelStats>>,
) -> Result<(), RusshError> {
    let mut tcp = TcpStream::connect(target_addr)
        .await
        .map_err(RusshError::IO)?;
    let mut stream = channel.into_stream();
    if let Some(stats) = stats {
        tokio::io::copy_bidirectional(&mut tcp, &mut stream)
            .await
            .map(|(sent, recv)| {
                stats.bytes_sent.fetch_add(sent, Ordering::Relaxed);
                stats.bytes_received.fetch_add(recv, Ordering::Relaxed);
            })
            .map_err(RusshError::IO)?;
    } else {
        tokio::io::copy_bidirectional(&mut tcp, &mut stream)
            .await
            .map_err(RusshError::IO)?;
    }
    Ok(())
}

/// Pump SSH channel messages until close.
pub async fn pump_channel(
    mut read_half: ChannelReadHalf,
    output: tokio::sync::mpsc::Sender<Vec<u8>>,
) {
    while let Some(msg) = read_half.wait().await {
        match msg {
            ChannelMsg::Data { data } => {
                if output.send(data.to_vec()).await.is_err() {
                    break;
                }
            }
            ChannelMsg::ExtendedData { data, .. } => {
                if output.send(data.to_vec()).await.is_err() {
                    break;
                }
            }
            ChannelMsg::ExitStatus { .. } | ChannelMsg::Close => break,
            _ => {}
        }
    }
}
