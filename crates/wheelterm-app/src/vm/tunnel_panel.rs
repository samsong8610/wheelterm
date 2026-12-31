//! Active tunnel list and mutations (mirrors [`TunnelManager`] snapshots).

use wheelterm_core::{
    CoreResult, DynamicTunnel, LocalTunnel, RemoteTunnel, TunnelRule, TunnelSnapshot,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelRow {
    pub rule: TunnelRule,
    pub active: bool,
    pub connections: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub remote_listen_port: Option<u16>,
}

#[derive(Debug, Default)]
pub struct TunnelPanelModel {
    pub rows: Vec<TunnelRow>,
}

impl TunnelPanelModel {
    pub fn sync_from_snapshots(&mut self, snapshots: &[TunnelSnapshot]) {
        self.rows = snapshots
            .iter()
            .map(|s| TunnelRow {
                rule: s.rule.clone(),
                active: s.active,
                connections: s.connection_count,
                bytes_sent: s.bytes_sent,
                bytes_received: s.bytes_received,
                remote_listen_port: s.remote_listen_port,
            })
            .collect();
    }

    pub fn rule_kind_label(rule: &TunnelRule) -> &'static str {
        match rule {
            TunnelRule::Local(_) => "-L",
            TunnelRule::Remote(_) => "-R",
            TunnelRule::Dynamic(_) => "-D",
        }
    }

    pub fn tunnel_address(rule: &TunnelRule) -> String {
        match rule {
            TunnelRule::Local(l) => format!("{}:{}", l.bind_host, l.bind_port),
            TunnelRule::Remote(r) => format!("{}:{}", r.bind_host, r.bind_port),
            TunnelRule::Dynamic(d) => format!("{}:{} (SOCKS)", d.bind_host, d.bind_port),
        }
    }

    pub fn rule_summary(rule: &TunnelRule) -> String {
        match rule {
            TunnelRule::Local(l) => format!(
                "{}:{} -> {}:{}",
                l.bind_host, l.bind_port, l.target_host, l.target_port
            ),
            TunnelRule::Remote(r) => format!(
                "{}:{} -> {}:{}",
                r.bind_host, r.bind_port, r.target_host, r.target_port
            ),
            TunnelRule::Dynamic(d) => format!("{}:{} (SOCKS5)", d.bind_host, d.bind_port),
        }
    }
}

/// Pending user input to create a tunnel (validated before RPC).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewTunnelDraft {
    pub kind: TunnelKindDraft,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TunnelKindDraft {
    #[default]
    Local,
    Remote,
    Dynamic,
}

impl NewTunnelDraft {
    pub fn validate_and_build(&self) -> CoreResult<TunnelRule> {
        if self.bind_port == 0 {
            return Err(wheelterm_core::CoreError::InvalidProfile(
                "bind port required".into(),
            ));
        }
        match self.kind {
            TunnelKindDraft::Local => Ok(TunnelRule::Local(LocalTunnel {
                bind_host: "127.0.0.1".into(),
                bind_port: self.bind_port,
                target_host: self.target_host.clone(),
                target_port: self.target_port,
            })),
            TunnelKindDraft::Remote => {
                if self.target_host.is_empty() {
                    return Err(wheelterm_core::CoreError::InvalidProfile(
                        "target host required".into(),
                    ));
                }
                Ok(TunnelRule::Remote(RemoteTunnel {
                    bind_host: "127.0.0.1".into(),
                    bind_port: self.bind_port,
                    target_host: self.target_host.clone(),
                    target_port: self.target_port,
                }))
            }
            TunnelKindDraft::Dynamic => Ok(TunnelRule::Dynamic(DynamicTunnel {
                bind_host: "127.0.0.1".into(),
                bind_port: self.bind_port,
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_and_labels() {
        let mut panel = TunnelPanelModel::default();
        let rule = TunnelRule::Local(LocalTunnel {
            bind_host: "127.0.0.1".into(),
            bind_port: 8080,
            target_host: "remote".into(),
            target_port: 80,
        });
        panel.sync_from_snapshots(&[TunnelSnapshot {
            rule: rule.clone(),
            active: true,
            connection_count: 2,
            bytes_sent: 10,
            bytes_received: 20,
            remote_listen_port: None,
        }]);
        assert_eq!(panel.rows.len(), 1);
        assert_eq!(TunnelPanelModel::rule_kind_label(&rule), "-L");
    }

    #[test]
    fn draft_builds_loopback_local() {
        let draft = NewTunnelDraft {
            kind: TunnelKindDraft::Local,
            bind_port: 9000,
            target_host: "db".into(),
            target_port: 5432,
        };
        let rule = draft.validate_and_build().unwrap();
        match rule {
            TunnelRule::Local(l) => assert_eq!(l.bind_host, "127.0.0.1"),
            _ => panic!("expected local"),
        }
    }

    #[test]
    fn dynamic_draft() {
        let draft = NewTunnelDraft {
            kind: TunnelKindDraft::Dynamic,
            bind_port: 1080,
            target_host: String::new(),
            target_port: 0,
        };
        match draft.validate_and_build().unwrap() {
            TunnelRule::Dynamic(d) => assert_eq!(d.bind_port, 1080),
            _ => panic!("expected dynamic"),
        }
    }
}
