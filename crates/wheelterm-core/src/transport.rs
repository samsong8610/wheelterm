use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::profile::TransportKind;
use crate::tunnel::TunnelRule;

/// Typed transport configuration (extensible via enum variants).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TransportConfig {
    Ssh(SshTransportConfig),
    Serial(SerialTransportConfig),
    LocalShell(LocalShellTransportConfig),
}

impl TransportConfig {
    pub fn kind(&self) -> TransportKind {
        match self {
            Self::Ssh(_) => TransportKind::Ssh,
            Self::Serial(_) => TransportKind::Serial,
            Self::LocalShell(_) => TransportKind::LocalShell,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshTransportConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// Reference id in a secret store / OS keyring — never written to SQLite as plaintext.
    #[serde(default)]
    pub password_secret_ref: Option<String>,
    #[serde(default)]
    pub private_key_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_key_passphrase: Option<String>,
    #[serde(default)]
    pub private_key_passphrase_secret_ref: Option<String>,
    #[serde(default)]
    pub tunnels: Vec<TunnelRule>,
    #[serde(default = "default_true")]
    pub strict_host_key_checking: bool,
    #[serde(default)]
    pub agent_forwarding: bool,
    /// Authenticate with keys from the local SSH agent (`SSH_AUTH_SOCK`).
    #[serde(default)]
    pub use_ssh_agent: bool,
    /// Ordered bastion hops (`ProxyJump`); each hop is reached through the previous connection.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proxy_jump: Vec<SshProxyHop>,
}

/// One hop in a `ProxyJump` chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshProxyHop {
    pub host: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
}

fn default_ssh_port() -> u16 {
    22
}

impl Default for SshProxyHop {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 22,
            username: None,
        }
    }
}

const fn default_true() -> bool {
    true
}

impl Default for SshTransportConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 22,
            username: String::new(),
            password: None,
            password_secret_ref: None,
            private_key_path: None,
            private_key_passphrase: None,
            private_key_passphrase_secret_ref: None,
            tunnels: Vec::new(),
            strict_host_key_checking: true,
            agent_forwarding: false,
            use_ssh_agent: false,
            proxy_jump: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialTransportConfig {
    pub port_name: String,
    pub baud_rate: u32,
    #[serde(default = "default_data_bits")]
    pub data_bits: u8,
    #[serde(default = "default_stop_bits")]
    pub stop_bits: StopBits,
    #[serde(default)]
    pub parity: Parity,
    #[serde(default)]
    pub flow_control: FlowControl,
    #[serde(default = "default_encoding")]
    pub encoding: String,
    #[serde(default)]
    pub hex_mode: bool,
    #[serde(default)]
    pub newline_conversion: NewlineConversion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dtr: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rts: Option<bool>,
}

fn default_data_bits() -> u8 {
    8
}

fn default_stop_bits() -> StopBits {
    StopBits::One
}

fn default_encoding() -> String {
    "utf-8".to_string()
}

impl Default for SerialTransportConfig {
    fn default() -> Self {
        Self {
            port_name: String::new(),
            baud_rate: 115_200,
            data_bits: default_data_bits(),
            stop_bits: default_stop_bits(),
            parity: Parity::None,
            flow_control: FlowControl::None,
            encoding: default_encoding(),
            hex_mode: false,
            newline_conversion: NewlineConversion::None,
            dtr: None,
            rts: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LocalShellTransportConfig {
    /// Executable path; `None` uses the platform default login shell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub env: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NewlineConversion {
    #[default]
    None,
    /// Map incoming CR to LF; map outgoing LF to CR on TX.
    CrToLf,
    /// Map incoming LF to CRLF; map outgoing LF to CRLF on TX.
    LfToCrLf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopBits {
    One,
    Two,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Parity {
    #[default]
    None,
    Odd,
    Even,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowControl {
    #[default]
    None,
    Software,
    Hardware,
}
