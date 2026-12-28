//! SSH connection lifecycle and multiplexing (Phase 1).

use wheelterm_core::{CoreError, CoreResult, Profile, TransportConfig};

#[derive(Debug)]
pub struct SshConnection {
    pub host: String,
    pub port: u16,
    pub username: String,
}

impl SshConnection {
    pub fn from_profile(profile: &Profile) -> CoreResult<Self> {
        let TransportConfig::Ssh(cfg) = &profile.transport else {
            return Err(CoreError::InvalidProfile("not ssh".into()));
        };
        if cfg.host.is_empty() {
            return Err(CoreError::InvalidProfile("host required".into()));
        }
        Ok(Self {
            host: cfg.host.clone(),
            port: cfg.port,
            username: cfg.username.clone(),
        })
    }
}
