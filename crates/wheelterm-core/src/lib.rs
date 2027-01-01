//! WheelTerm core domain models and connection abstractions.

mod capabilities;
mod error;
mod file_transfer;
pub mod middleware;
mod paths;
mod profile;
mod provider;
mod registry;
mod session;
mod session_logger;
mod transport;
mod tunnel;

pub use capabilities::{FileTransferCapable, TunnelCapable};
pub use error::{CoreError, CoreResult};
pub use file_transfer::{RemoteDirEntry, TransferCancellation, TransferProgress};
pub use middleware::{
    MultilinePasteGuard, OscFilterMiddleware, PasteContext, PasteIntercept, PasteMiddleware,
};
pub use paths::{
    is_directory_writable, purge_logs_older_than_retention, purge_stale_logs, WheeltermPaths,
};
pub use profile::{BehaviorOnSessionEnd, Profile, ProfileGroup, ProfileId, TransportKind};
pub use provider::ConnectionProvider;
pub use registry::ProviderRegistry;
pub use session::{SessionHandle, SessionId, SessionMiddleware, TerminalSession};
pub use session_logger::{SessionLoggerMiddleware, SessionLoggerOptions};
pub use transport::{
    FlowControl, LocalShellTransportConfig, NewlineConversion, Parity, SerialTransportConfig,
    SshProxyHop, SshTransportConfig, StopBits, TransportConfig,
};
pub use tunnel::{DynamicTunnel, LocalTunnel, RemoteTunnel, TunnelRule, TunnelSnapshot};

#[cfg(test)]
mod d3d11_shader_assets;
#[cfg(test)]
mod unit_tests;
