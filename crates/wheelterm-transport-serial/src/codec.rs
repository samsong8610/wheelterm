//! Encoding, newline mapping, and hex view / TX parsing for serial streams.

use thiserror::Error;
use wheelterm_core::NewlineConversion;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum HexParseError {
    #[error("empty hex string")]
    Empty,
    #[error("invalid hex at token `{token}`")]
    InvalidToken { token: String },
    #[error("odd-length hex nibbles in `{token}`")]
    OddLength { token: String },
}

/// Format bytes as upper-case hex groups (`AA 55 01`).
pub fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parse user hex input (`AA 55 01`, mixed case, flexible whitespace).
pub fn parse_hex_tx(input: &str) -> Result<Vec<u8>, HexParseError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(HexParseError::Empty);
    }
    let mut out = Vec::new();
    for token in trimmed.split_whitespace() {
        if token.len() % 2 != 0 {
            return Err(HexParseError::OddLength {
                token: token.to_string(),
            });
        }
        let mut i = 0;
        while i < token.len() {
            let pair = &token[i..i + 2];
            let byte = u8::from_str_radix(pair, 16).map_err(|_| HexParseError::InvalidToken {
                token: pair.to_string(),
            })?;
            out.push(byte);
            i += 2;
        }
    }
    Ok(out)
}

pub fn decode_text(encoding: &str, bytes: &[u8]) -> String {
    match encoding.to_ascii_lowercase().as_str() {
        "gbk" | "gb2312" => {
            let (cow, _, _) = encoding_rs::GBK.decode(bytes);
            cow.into_owned()
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

pub fn encode_text(encoding: &str, text: &str) -> Vec<u8> {
    match encoding.to_ascii_lowercase().as_str() {
        "gbk" | "gb2312" => {
            let (cow, _, _) = encoding_rs::GBK.encode(text);
            cow.into_owned()
        }
        _ => text.as_bytes().to_vec(),
    }
}

pub fn convert_rx_newlines(data: &mut Vec<u8>, mode: NewlineConversion) {
    match mode {
        NewlineConversion::None => {}
        NewlineConversion::CrToLf => {
            for byte in data.iter_mut() {
                if *byte == b'\r' {
                    *byte = b'\n';
                }
            }
        }
        NewlineConversion::LfToCrLf => {
            let mut i = 0;
            while i < data.len() {
                if data[i] == b'\n' {
                    data.insert(i, b'\r');
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }
}

pub fn convert_tx_newlines(data: &mut Vec<u8>, mode: NewlineConversion) {
    match mode {
        NewlineConversion::None => {}
        NewlineConversion::CrToLf => {
            let mut i = 0;
            while i < data.len() {
                if data[i] == b'\n' {
                    data[i] = b'\r';
                }
                i += 1;
            }
        }
        NewlineConversion::LfToCrLf => {
            let mut i = 0;
            while i < data.len() {
                if data[i] == b'\n' {
                    data.insert(i, b'\r');
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }
}

/// Process raw RX bytes into terminal/display bytes (encoding + optional hex view).
pub fn process_rx(
    raw: &[u8],
    encoding: &str,
    hex_mode: bool,
    newline: NewlineConversion,
) -> Vec<u8> {
    let mut data = raw.to_vec();
    convert_rx_newlines(&mut data, newline);
    if hex_mode {
        let line = format!("{}\n", format_hex(&data));
        line.into_bytes()
    } else {
        encode_text(encoding, &decode_text(encoding, &data))
    }
}

/// Process user TX bytes/string into wire bytes.
pub fn process_tx(
    input: &[u8],
    encoding: &str,
    hex_mode: bool,
    newline: NewlineConversion,
) -> Result<Vec<u8>, HexParseError> {
    let mut data = if hex_mode {
        parse_hex_tx(std::str::from_utf8(input).unwrap_or_default())?
    } else {
        let text = decode_text(encoding, input);
        encode_text(encoding, &text)
    };
    convert_tx_newlines(&mut data, newline);
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_format_and_parse() {
        let bytes = vec![0xAA, 0x55, 0x01];
        assert_eq!(format_hex(&bytes), "AA 55 01");
        assert_eq!(parse_hex_tx("aa 55 01").unwrap(), bytes);
        assert_eq!(parse_hex_tx("AA55 01").unwrap(), bytes);
        assert!(matches!(
            parse_hex_tx("GG"),
            Err(HexParseError::InvalidToken { .. })
        ));
        assert!(matches!(
            parse_hex_tx("ABC"),
            Err(HexParseError::OddLength { .. })
        ));
    }

    #[test]
    fn gbk_roundtrip_sample() {
        let utf8 = "中文";
        let gbk = encode_text("gbk", utf8);
        let back = decode_text("gbk", &gbk);
        assert_eq!(back, utf8);
    }

    #[test]
    fn newline_bidirectional() {
        let mut rx = b"a\r\nb".to_vec();
        convert_rx_newlines(&mut rx, NewlineConversion::CrToLf);
        assert_eq!(rx, b"a\n\nb".to_vec());

        let mut tx = b"hi\n".to_vec();
        convert_tx_newlines(&mut tx, NewlineConversion::LfToCrLf);
        assert_eq!(tx, b"hi\r\n".to_vec());
    }

    #[test]
    fn hex_rx_view() {
        let out = process_rx(&[0x01, 0x02], "utf-8", true, NewlineConversion::None);
        assert_eq!(out, b"01 02\n".to_vec());
    }
}
