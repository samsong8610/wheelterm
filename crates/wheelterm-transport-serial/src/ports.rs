//! Serial port enumeration — safe on CI hosts with no devices.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialPortInfo {
    pub port_name: String,
    pub description: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
}

/// List available serial ports. Returns an empty vector instead of panicking when none exist.
pub fn list_available_ports() -> Vec<SerialPortInfo> {
    match serialport::available_ports() {
        Ok(ports) => ports
            .into_iter()
            .map(|info| {
                let description = match &info.port_type {
                    serialport::SerialPortType::UsbPort(usb) => (
                        Some(usb.vid),
                        Some(usb.pid),
                        usb.product
                            .clone()
                            .or_else(|| usb.manufacturer.clone())
                            .unwrap_or_else(|| info.port_name.clone()),
                    ),
                    serialport::SerialPortType::PciPort => (None, None, info.port_name.clone()),
                    serialport::SerialPortType::BluetoothPort => {
                        (None, None, info.port_name.clone())
                    }
                    serialport::SerialPortType::Unknown => (None, None, info.port_name.clone()),
                };
                let (vid, pid, description) = description;
                SerialPortInfo {
                    port_name: info.port_name,
                    description,
                    vid,
                    pid,
                }
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_ports_never_panics() {
        let _ = list_available_ports();
    }
}
