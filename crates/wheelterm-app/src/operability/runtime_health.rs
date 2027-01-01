//! Headless runtime health snapshot (GUI feeds live counters).

use serde::{Deserialize, Serialize};
use wheelterm_core::WheeltermPaths;
use wheelterm_terminal::ScrollbackMemoryBudget;

use crate::logging::current_global_log_level;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TunnelTrafficTotals {
    pub active_tunnels: u32,
    pub bytes_sent: u64,
    pub bytes_received: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeHealthInputs {
    pub active_ssh_connections: u32,
    pub active_terminal_channels: u32,
    pub tunnel_totals: TunnelTrafficTotals,
    pub disconnect_count: u64,
    pub memory_budget: ScrollbackMemoryBudget,
    pub offscreen_tabs: u32,
    pub last_notice: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeHealthSnapshot {
    pub active_ssh_connections: u32,
    pub active_terminal_channels: u32,
    pub active_tunnels: u32,
    pub tunnel_bytes_sent: u64,
    pub tunnel_bytes_received: u64,
    pub disconnect_count: u64,
    pub memory_active_scrollback: usize,
    pub memory_inactive_scrollback: usize,
    pub offscreen_tabs: u32,
    pub log_level: String,
    pub log_dir: String,
    pub last_notice: String,
}

impl RuntimeHealthSnapshot {
    pub fn capture(paths: &WheeltermPaths, inputs: &RuntimeHealthInputs) -> Self {
        Self {
            active_ssh_connections: inputs.active_ssh_connections,
            active_terminal_channels: inputs.active_terminal_channels,
            active_tunnels: inputs.tunnel_totals.active_tunnels,
            tunnel_bytes_sent: inputs.tunnel_totals.bytes_sent,
            tunnel_bytes_received: inputs.tunnel_totals.bytes_received,
            disconnect_count: inputs.disconnect_count,
            memory_active_scrollback: inputs.memory_budget.active_scrollback_lines,
            memory_inactive_scrollback: inputs.memory_budget.inactive_scrollback_lines,
            offscreen_tabs: inputs.offscreen_tabs,
            log_level: current_global_log_level(),
            log_dir: paths.logs_app_dir().display().to_string(),
            last_notice: inputs.last_notice.clone(),
        }
    }

    /// Center status-bar metrics only (no transient left-line notices).
    pub fn status_bar_metrics(&self) -> String {
        format!(
            "SSH:{} ch:{} tunnels:{} | {}",
            self.active_ssh_connections,
            self.active_terminal_channels,
            self.active_tunnels,
            self.log_level,
        )
    }

    #[deprecated(note = "use status_bar_metrics for the status bar center strip")]
    pub fn status_bar_summary(&self) -> String {
        self.status_bar_metrics()
    }

    pub fn lines_for_display(&self) -> Vec<String> {
        vec![
            format!("Active SSH connections: {}", self.active_ssh_connections),
            format!(
                "Active terminal channels: {}",
                self.active_terminal_channels
            ),
            format!(
                "Active tunnels: {} (sent {} B, received {} B)",
                self.active_tunnels, self.tunnel_bytes_sent, self.tunnel_bytes_received
            ),
            format!("Disconnect events: {}", self.disconnect_count),
            format!(
                "Terminal memory policy: active scrollback {}, inactive {}, off-screen tabs {}",
                self.memory_active_scrollback, self.memory_inactive_scrollback, self.offscreen_tabs
            ),
            format!("Log level: {}", self.log_level),
            format!("Log directory: {}", self.log_dir),
            format!(
                "Last notice: {}",
                if self.last_notice.is_empty() {
                    "(none)"
                } else {
                    self.last_notice.as_str()
                }
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn snapshot_aggregates_inputs() {
        let dir = tempdir().unwrap();
        let paths = WheeltermPaths::with_root(dir.path().to_path_buf());
        let inputs = RuntimeHealthInputs {
            active_ssh_connections: 2,
            active_terminal_channels: 3,
            tunnel_totals: TunnelTrafficTotals {
                active_tunnels: 1,
                bytes_sent: 100,
                bytes_received: 200,
            },
            disconnect_count: 4,
            memory_budget: ScrollbackMemoryBudget::default(),
            offscreen_tabs: 1,
            last_notice: "test warning".into(),
        };
        let snap = RuntimeHealthSnapshot::capture(&paths, &inputs);
        assert_eq!(snap.active_ssh_connections, 2);
        assert_eq!(snap.active_terminal_channels, 3);
        assert_eq!(snap.active_tunnels, 1);
        assert_eq!(snap.tunnel_bytes_sent, 100);
        assert_eq!(snap.disconnect_count, 4);
        assert!(snap.status_bar_metrics().contains("SSH:2"));
        assert!(!snap.status_bar_metrics().contains("test warning"));
        assert!(snap
            .lines_for_display()
            .iter()
            .any(|l| l.contains("test warning")));
    }
}
