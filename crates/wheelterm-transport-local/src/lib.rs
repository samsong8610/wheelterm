//! Local shell via `portable-pty`.

mod provider;
mod session;

pub use provider::LocalShellProvider;
pub use session::LocalShellSession;
pub use wheelterm_core::LocalShellTransportConfig;

#[cfg(test)]
mod integration;
