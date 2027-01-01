//! Status bar text layout helpers (headless).

use crate::operability::RuntimeHealthSnapshot;

/// Left-side transient status message (connection events, etc.). Health summary lives on the right only.
pub fn status_bar_left_text(transient: &str, zoom_percent: i32) -> String {
    let trimmed = transient.trim();
    if trimmed.is_empty() {
        format!("Zoom {zoom_percent}%")
    } else {
        format!("{trimmed} · Zoom {zoom_percent}%")
    }
}

/// Truncate overflow with ellipsis for narrow windows (logical character count).
pub fn truncate_status_end(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn status_bar_center_metrics(health: &RuntimeHealthSnapshot) -> String {
    health.status_bar_metrics()
}

pub fn status_bar_right_segments(
    health: &RuntimeHealthSnapshot,
    tunnel_count: u32,
    sync_on: bool,
) -> Vec<String> {
    vec![
        health.status_bar_metrics(),
        format!("Tunnels: {tunnel_count}"),
        if sync_on {
            "Sync: on".into()
        } else {
            "Sync: off".into()
        },
        "Logs".into(),
        "Diag ZIP".into(),
        "Health".into(),
        "Lock".into(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operability::RuntimeHealthSnapshot;

    #[test]
    fn left_omits_duplicate_health_summary() {
        let left = status_bar_left_text("Connected prod", 100);
        assert!(left.contains("Connected prod"));
        assert!(!left.contains("SSH:"));
    }

    #[test]
    fn truncate_adds_ellipsis() {
        let s = truncate_status_end("abcdefghijklmnopqrstuvwxyz", 10);
        assert_eq!(s.chars().count(), 10);
        assert!(s.ends_with('…'));
    }

    #[test]
    fn long_cjk_status_fits_single_line_budget() {
        let msg = "请初始化本地保险库主密码，或选择仅使用系统 Keyring";
        let left = truncate_status_end(&status_bar_left_text(msg, 100), 72);
        assert!(left.chars().count() <= 72);
        assert!(!left.contains('\n'));
    }

    #[test]
    fn center_metrics_omit_transient_notice() {
        let health = RuntimeHealthSnapshot {
            active_ssh_connections: 0,
            active_terminal_channels: 0,
            active_tunnels: 0,
            tunnel_bytes_sent: 0,
            tunnel_bytes_received: 0,
            disconnect_count: 0,
            memory_active_scrollback: 0,
            memory_inactive_scrollback: 0,
            offscreen_tabs: 0,
            log_level: "info".into(),
            log_dir: "/tmp".into(),
            last_notice: "No ~/.ssh/config found".into(),
        };
        let center = status_bar_center_metrics(&health);
        assert!(center.contains("SSH:0"));
        assert!(!center.contains("No ~/.ssh/config"));
        let left = status_bar_left_text("No ~/.ssh/config found", 100);
        assert!(left.contains("No ~/.ssh/config found"));
        assert!(!left.contains("SSH:"));
    }

    #[test]
    fn right_segments_include_lock_and_health() {
        let health = RuntimeHealthSnapshot {
            active_ssh_connections: 1,
            active_terminal_channels: 1,
            active_tunnels: 2,
            tunnel_bytes_sent: 0,
            tunnel_bytes_received: 0,
            disconnect_count: 0,
            memory_active_scrollback: 5000,
            memory_inactive_scrollback: 1000,
            offscreen_tabs: 0,
            log_level: "info".into(),
            log_dir: "/tmp".into(),
            last_notice: String::new(),
        };
        let segs = status_bar_right_segments(&health, 2, true);
        assert_eq!(segs.last().map(String::as_str), Some("Lock"));
        assert!(segs.iter().any(|s| s.starts_with("SSH:")));
        assert!(segs.iter().any(|s| s == "Tunnels: 2"));
    }
}
