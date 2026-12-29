use std::sync::Arc;

use parking_lot::RwLock;
use russh::client::{self, ChannelOpenHandle, Handler, Msg};
use russh::keys::PublicKeyOrCertificate;
use russh::Channel;
use russh::Error as RusshError;
use russh::{ChannelMsg, ChannelOpenFailure, ChannelReadHalf};
use tokio::net::TcpStream;
use tracing::{debug, warn};
use wheelterm_core::RemoteTunnel;

use crate::host_key::KnownHostsPolicy;

#[derive(Clone)]
pub struct WheeltermSshHandler {
    pub host: String,
    pub port: u16,
    pub policy: KnownHostsPolicy,
    pub remote_whitelist: Arc<RwLock<Vec<RemoteTunnel>>>,
}

impl Handler for WheeltermSshHandler {
    type Error = RusshError;

    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let public = key.public_key();
        Ok(self
            .policy
            .check(&self.host, self.port, &public)
            .unwrap_or(false))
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
        let allowed = self.remote_whitelist.read().iter().any(|rule| {
            (rule.target_host == connected_address || rule.target_host == "localhost")
                && rule.target_port == connected_port as u16
        });
        if !allowed {
            warn!(
                %connected_address,
                connected_port,
                "rejected remote forward channel — not in whitelist"
            );
            reply
                .reject(ChannelOpenFailure::AdministrativelyProhibited)
                .await;
            return Ok(());
        }
        reply.accept().await;
        let host = connected_address.to_owned();
        tokio::spawn(async move {
            if let Err(err) = proxy_forwarded_channel(channel, host, connected_port).await {
                debug!(?err, "remote forward proxy ended");
            }
        });
        Ok(())
    }
}

async fn proxy_forwarded_channel(
    channel: Channel<Msg>,
    host: String,
    port: u32,
) -> Result<(), RusshError> {
    let addr = format!("{host}:{port}");
    let mut tcp = TcpStream::connect(&addr).await.map_err(RusshError::IO)?;
    let mut stream = channel.into_stream();
    tokio::io::copy_bidirectional(&mut tcp, &mut stream)
        .await
        .map_err(RusshError::IO)?;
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
