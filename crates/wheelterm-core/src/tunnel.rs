use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TunnelRule {
    Local(LocalTunnel),
    Remote(RemoteTunnel),
    Dynamic(DynamicTunnel),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalTunnel {
    pub bind_host: String,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTunnel {
    pub bind_host: String,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicTunnel {
    pub bind_host: String,
    pub bind_port: u16,
}

/// Runtime status for an active port-forward rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelSnapshot {
    pub rule: TunnelRule,
    pub active: bool,
    pub connection_count: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    /// Server-assigned listen port for `-R` when `bind_port` was 0.
    pub remote_listen_port: Option<u16>,
}
