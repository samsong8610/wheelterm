//! ANSI / CSI escape stripping for session logs.

/// Remove ANSI escape sequences from terminal output while keeping printable text.
pub fn strip_ansi_escapes(input: &[u8]) -> String {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        if b == 0x1b {
            if i + 1 < input.len() && input[i + 1] == b'[' {
                i += 2;
                while i < input.len() {
                    let c = input[i];
                    if c.is_ascii_alphabetic() {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            if i + 1 < input.len() && input[i + 1] == b']' {
                i += 2;
                while i < input.len() {
                    let c = input[i];
                    if c == 0x07 {
                        i += 1;
                        break;
                    }
                    if c == 0x1b && i + 1 < input.len() && input[i + 1] == b'\\' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
        }
        if b == 0x0d {
            i += 1;
            continue;
        }
        out.push(b);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_sgr_and_preserves_text() {
        let raw = b"\x1b[31mred\x1b[0m plain";
        assert_eq!(strip_ansi_escapes(raw), "red plain");
    }

    #[test]
    fn strips_osc_sequences() {
        let raw = b"ok\x1b]0;title\x07end";
        assert_eq!(strip_ansi_escapes(raw), "okend");
    }
}
