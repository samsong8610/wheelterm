//! Serial port transport (tokio-serial / serialport) — Phase 2.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use wheelterm_core::{
    ConnectionProvider, CoreError, CoreResult, FlowControl, Parity, Profile, SerialTransportConfig,
    SessionHandle, StopBits, TerminalSession, TransportConfig, TransportKind,
};

pub use wheelterm_core::SerialTransportConfig as CoreSerialConfig;

#[derive(Debug, Error)]
pub enum SerialTransportError {
    #[error("invalid serial settings: {0}")]
    InvalidSettings(String),
}

/// Extended serial options used by the provider UI (mirrors core + UX fields).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialSettings {
    pub port_name: String,
    pub baud_rate: u32,
    pub data_bits: u8,
    pub stop_bits: StopBits,
    pub parity: Parity,
    pub flow_control: FlowControl,
    pub encoding: String,
    pub hex_mode: bool,
    #[serde(default)]
    pub newline_conversion: NewlineConversion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NewlineConversion {
    #[default]
    None,
    CrToLf,
    LfToCrLf,
}

impl SerialSettings {
    pub fn from_core(cfg: &SerialTransportConfig) -> Self {
        Self {
            port_name: cfg.port_name.clone(),
            baud_rate: cfg.baud_rate,
            data_bits: cfg.data_bits,
            stop_bits: cfg.stop_bits,
            parity: cfg.parity,
            flow_control: cfg.flow_control,
            encoding: cfg.encoding.clone(),
            hex_mode: cfg.hex_mode,
            newline_conversion: NewlineConversion::None,
        }
    }

    pub fn validate(&self) -> Result<(), SerialTransportError> {
        if self.port_name.is_empty() {
            return Err(SerialTransportError::InvalidSettings(
                "port_name required".into(),
            ));
        }
        if self.baud_rate == 0 {
            return Err(SerialTransportError::InvalidSettings(
                "baud_rate must be > 0".into(),
            ));
        }
        Ok(())
    }
}

pub struct SerialProvider;

impl Default for SerialProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SerialProvider {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl ConnectionProvider for SerialProvider {
    fn kind(&self) -> TransportKind {
        TransportKind::Serial
    }

    fn display_name(&self) -> &'static str {
        "Serial"
    }

    async fn connect(&self, profile: &Profile) -> CoreResult<SessionHandle> {
        let settings = Self::settings_from_profile(profile)?;
        settings
            .validate()
            .map_err(|e| CoreError::InvalidProfile(e.to_string()))?;
        Ok(SessionHandle {
            id: uuid::Uuid::new_v4(),
            profile_id: profile.id,
        })
    }

    async fn open_terminal(&self, session: &SessionHandle) -> CoreResult<Box<dyn TerminalSession>> {
        Ok(Box::new(SerialTerminalSession::stub(session.clone())))
    }
}

impl SerialProvider {
    fn settings_from_profile(profile: &Profile) -> CoreResult<SerialSettings> {
        match &profile.transport {
            TransportConfig::Serial(cfg) => Ok(SerialSettings::from_core(cfg)),
            other => Err(CoreError::InvalidProfile(format!(
                "expected serial, got {:?}",
                other.kind()
            ))),
        }
    }
}

#[derive(Debug, Clone)]
struct SerialTerminalSession {
    handle: SessionHandle,
}

impl SerialTerminalSession {
    fn stub(handle: SessionHandle) -> Self {
        Self { handle }
    }
}

#[async_trait]
impl TerminalSession for SerialTerminalSession {
    fn handle(&self) -> &SessionHandle {
        &self.handle
    }

    async fn write(&self, _data: &[u8]) -> CoreResult<()> {
        Ok(())
    }

    async fn resize(&self, _cols: u16, _rows: u16) -> CoreResult<()> {
        Ok(())
    }

    async fn kill(&self) -> CoreResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::Profile;

    #[test]
    fn serial_settings_validation() {
        let mut s = SerialSettings::from_core(&SerialTransportConfig::default());
        assert!(s.validate().is_err());
        s.port_name = "ttyUSB0".into();
        assert!(s.validate().is_ok());
    }

    #[tokio::test]
    async fn serial_provider_register_connect() {
        let provider = SerialProvider::new();
        assert_eq!(provider.kind(), TransportKind::Serial);
        let profile = Profile::new(
            "serial",
            TransportConfig::Serial(SerialTransportConfig {
                port_name: "COM1".into(),
                baud_rate: 115_200,
                ..Default::default()
            }),
        );
        let handle = provider.connect(&profile).await.unwrap();
        assert_eq!(handle.profile_id, profile.id);
    }
}
