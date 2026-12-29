//! WheelTerm core domain models and connection abstractions.

mod capabilities;
mod error;
pub mod middleware;
mod profile;
mod provider;
mod registry;
mod session;
mod transport;
mod tunnel;

pub use capabilities::{FileTransferCapable, TunnelCapable};
pub use error::{CoreError, CoreResult};
pub use middleware::{
    MultilinePasteGuard, OscFilterMiddleware, PasteContext, PasteIntercept, PasteMiddleware,
};
pub use profile::{BehaviorOnSessionEnd, Profile, ProfileGroup, ProfileId, TransportKind};
pub use provider::ConnectionProvider;
pub use registry::ProviderRegistry;
pub use session::{SessionHandle, SessionId, SessionMiddleware, TerminalSession};
pub use transport::{
    FlowControl, LocalShellTransportConfig, NewlineConversion, Parity, SerialTransportConfig,
    SshTransportConfig, StopBits, TransportConfig,
};
pub use tunnel::{DynamicTunnel, LocalTunnel, RemoteTunnel, TunnelRule, TunnelSnapshot};

#[cfg(test)]
mod unit_tests;
