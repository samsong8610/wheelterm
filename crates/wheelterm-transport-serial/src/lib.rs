//! Serial port transport (tokio-serial / serialport).

mod codec;
mod ports;
mod provider;
mod session;
mod settings;

pub use codec::{format_hex, parse_hex_tx, HexParseError};
pub use ports::{list_available_ports, SerialPortInfo};
pub use provider::SerialProvider;
pub use session::SerialTerminalSession;
pub use settings::{validate_serial_config, SettingsError, BAUD_PRESETS};
pub use wheelterm_core::SerialTransportConfig;
