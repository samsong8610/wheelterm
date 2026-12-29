//! [`SerialTerminalSession`] — async read/write with encoding and hex mode.

use std::sync::Arc;

use async_trait::async_trait;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, Mutex};
use tokio_serial::{SerialPort, SerialStream};
use wheelterm_core::{
    CoreError, CoreResult, SerialTransportConfig, SessionHandle, TerminalSession,
};

use crate::codec::{process_rx, process_tx};
use crate::settings::{
    map_data_bits, map_flow_control, map_parity, map_stop_bits, validate_serial_config,
};

struct Inner {
    handle: SessionHandle,
    config: SerialTransportConfig,
    write_tx: mpsc::Sender<Vec<u8>>,
    shutdown: Mutex<bool>,
}

pub struct SerialTerminalSession {
    inner: Arc<Inner>,
    pub output_rx: mpsc::Receiver<Vec<u8>>,
    io_join: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl SerialTerminalSession {
    pub(crate) fn inner_handle(&self) -> &SessionHandle {
        &self.inner.handle
    }

    pub async fn open(handle: SessionHandle, config: SerialTransportConfig) -> CoreResult<Self> {
        validate_serial_config(&config).map_err(|e| CoreError::InvalidProfile(e.to_string()))?;

        let mut builder = tokio_serial::new(&config.port_name, config.baud_rate);
        builder = builder
            .data_bits(
                map_data_bits(config.data_bits)
                    .map_err(|e| CoreError::InvalidProfile(e.to_string()))?,
            )
            .stop_bits(map_stop_bits(config.stop_bits))
            .parity(map_parity(config.parity))
            .flow_control(map_flow_control(config.flow_control));

        let mut port = SerialStream::open(&builder)
            .map_err(|e| CoreError::Transport(format!("serial open: {e}")))?;

        if let Some(dtr) = config.dtr {
            let _ = port.write_data_terminal_ready(dtr);
        }
        if let Some(rts) = config.rts {
            let _ = port.write_request_to_send(rts);
        }

        let (output_tx, output_rx) = mpsc::channel(256);
        let (write_tx, write_rx) = mpsc::channel::<Vec<u8>>(64);

        let inner = Arc::new(Inner {
            handle: handle.clone(),
            config: config.clone(),
            write_tx,
            shutdown: Mutex::new(false),
        });

        let io_inner = inner.clone();
        let io_join =
            tokio::spawn(async move { io_loop(port, io_inner, write_rx, output_tx).await });

        Ok(Self {
            inner,
            output_rx,
            io_join: Mutex::new(Some(io_join)),
        })
    }

    pub async fn recv_output(&mut self) -> Option<Vec<u8>> {
        self.output_rx.recv().await
    }
}

async fn io_loop(
    port: SerialStream,
    inner: Arc<Inner>,
    mut write_rx: mpsc::Receiver<Vec<u8>>,
    output_tx: mpsc::Sender<Vec<u8>>,
) {
    let (mut reader, mut writer) = tokio::io::split(port);
    let cfg = inner.config.clone();
    let mut buf = [0u8; 4096];

    loop {
        if *inner.shutdown.lock().await {
            break;
        }
        tokio::select! {
            read = reader.read(&mut buf) => {
                match read {
                    Ok(0) => break,
                    Ok(n) => {
                        let processed = process_rx(&buf[..n], &cfg.encoding, cfg.hex_mode, cfg.newline_conversion);
                        if output_tx.send(processed).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            Some(wire) = write_rx.recv() => {
                if let Err(err) = writer.write_all(&wire).await {
                    let _ = output_tx.send(format!("serial write error: {err}\n").into_bytes()).await;
                    break;
                }
            }
            else => break,
        }
    }
}

#[async_trait]
impl TerminalSession for SerialTerminalSession {
    fn handle(&self) -> &SessionHandle {
        &self.inner.handle
    }

    async fn write(&self, data: &[u8]) -> CoreResult<()> {
        let wire = process_tx(
            data,
            &self.inner.config.encoding,
            self.inner.config.hex_mode,
            self.inner.config.newline_conversion,
        )
        .map_err(|e| CoreError::Transport(e.to_string()))?;
        self.inner
            .write_tx
            .send(wire)
            .await
            .map_err(|e| CoreError::Transport(format!("serial write channel: {e}")))?;
        Ok(())
    }

    async fn resize(&self, _cols: u16, _rows: u16) -> CoreResult<()> {
        Ok(())
    }

    async fn kill(&self) -> CoreResult<()> {
        *self.inner.shutdown.lock().await = true;
        if let Some(join) = self.io_join.lock().await.take() {
            join.abort();
        }
        Ok(())
    }
}

/// Virtual codec round-trip helper for unit tests (no hardware).
#[cfg(test)]
pub async fn virtual_stream_roundtrip(
    config: &SerialTransportConfig,
    tx_input: &[u8],
    wire_echo: &[u8],
) -> CoreResult<Vec<u8>> {
    validate_serial_config(config).map_err(|e| CoreError::InvalidProfile(e.to_string()))?;
    let wire = process_tx(
        tx_input,
        &config.encoding,
        config.hex_mode,
        config.newline_conversion,
    )
    .map_err(|e| CoreError::Transport(e.to_string()))?;
    assert_eq!(wire, wire_echo);
    Ok(process_rx(
        wire_echo,
        &config.encoding,
        config.hex_mode,
        config.newline_conversion,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wheelterm_core::NewlineConversion;

    #[tokio::test]
    async fn virtual_roundtrip_utf8() {
        let cfg = SerialTransportConfig {
            port_name: "virt".into(),
            baud_rate: 115_200,
            newline_conversion: NewlineConversion::LfToCrLf,
            ..Default::default()
        };
        let out = virtual_stream_roundtrip(&cfg, b"hi\n", b"hi\r\n")
            .await
            .unwrap();
        assert!(!out.is_empty());
    }
}
