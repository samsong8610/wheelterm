//! Serial parameter validation and mapping to `serialport` types.

use serialport::{DataBits, FlowControl as SpFlow, Parity as SpParity, StopBits as SpStop};
use thiserror::Error;
use wheelterm_core::{FlowControl, Parity, SerialTransportConfig, StopBits};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SettingsError {
    #[error("port_name required")]
    MissingPort,
    #[error("baud_rate must be > 0")]
    InvalidBaud,
    #[error("unsupported data_bits: {0}")]
    InvalidDataBits(u8),
    #[error("invalid flow control for data_bits/parity combination")]
    InvalidCombination,
}

pub const BAUD_PRESETS: &[u32] = &[
    300, 1200, 2400, 4800, 9600, 19_200, 38_400, 57_600, 115_200, 230_400, 460_800, 921_600,
];

pub fn validate_serial_config(cfg: &SerialTransportConfig) -> Result<(), SettingsError> {
    if cfg.port_name.trim().is_empty() {
        return Err(SettingsError::MissingPort);
    }
    if cfg.baud_rate == 0 {
        return Err(SettingsError::InvalidBaud);
    }
    if !(5..=8).contains(&cfg.data_bits) {
        return Err(SettingsError::InvalidDataBits(cfg.data_bits));
    }
    Ok(())
}

pub fn map_data_bits(bits: u8) -> Result<DataBits, SettingsError> {
    match bits {
        5 => Ok(DataBits::Five),
        6 => Ok(DataBits::Six),
        7 => Ok(DataBits::Seven),
        8 => Ok(DataBits::Eight),
        other => Err(SettingsError::InvalidDataBits(other)),
    }
}

pub fn map_stop_bits(bits: StopBits) -> SpStop {
    match bits {
        StopBits::One => SpStop::One,
        StopBits::Two => SpStop::Two,
    }
}

pub fn map_parity(parity: Parity) -> SpParity {
    match parity {
        Parity::None => SpParity::None,
        Parity::Odd => SpParity::Odd,
        Parity::Even => SpParity::Even,
    }
}

pub fn map_flow_control(flow: FlowControl) -> SpFlow {
    match flow {
        FlowControl::None => SpFlow::None,
        FlowControl::Software => SpFlow::Software,
        FlowControl::Hardware => SpFlow::Hardware,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::SerialTransportConfig;

    #[test]
    fn validates_baud_and_port() {
        let mut cfg = SerialTransportConfig::default();
        assert!(matches!(
            validate_serial_config(&cfg),
            Err(SettingsError::MissingPort)
        ));
        cfg.port_name = "ttyUSB0".into();
        assert!(validate_serial_config(&cfg).is_ok());
        cfg.baud_rate = 0;
        assert!(matches!(
            validate_serial_config(&cfg),
            Err(SettingsError::InvalidBaud)
        ));
    }
}
