//! OpenSSH `~/.ssh/config` import via `ssh2-config` (M2.4).

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use ssh2_config::{ForwardAgent, ForwardDestination, ForwardListen, ParseRule, SshConfig};
use wheelterm_core::{CoreError, CoreResult, SshProxyHop, SshTransportConfig, TunnelRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportWarningSeverity {
    Info,
    Risk,
    Security,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportWarning {
    pub severity: ImportWarningSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshConfigImportEntry {
    /// Host block label (first pattern).
    pub label: String,
    pub patterns: Vec<String>,
    pub draft: SshTransportConfig,
    pub profile_name: String,
    pub warnings: Vec<ImportWarning>,
    /// When false, user must explicitly acknowledge risks before import.
    pub import_allowed: bool,
}

#[derive(Debug, Default)]
pub struct SshConfigImporter;

impl SshConfigImporter {
    pub fn new() -> Self {
        Self
    }

    pub fn load_from_path(&self, path: &Path) -> CoreResult<Vec<SshConfigImportEntry>> {
        let file = File::open(path)
            .map_err(|e| CoreError::InvalidProfile(format!("open ssh config: {e}")))?;
        let mut reader = BufReader::new(file);
        self.load_from_reader(&mut reader)
    }

    pub fn load_from_reader<R: Read + BufRead>(
        &self,
        reader: &mut R,
    ) -> CoreResult<Vec<SshConfigImportEntry>> {
        let config = SshConfig::default()
            .parse(reader, ParseRule::ALLOW_UNKNOWN_FIELDS)
            .map_err(|e| CoreError::InvalidProfile(format!("parse ssh config: {e}")))?;
        Ok(Self::entries_from_config(&config))
    }

    pub fn entries_from_config(config: &SshConfig) -> Vec<SshConfigImportEntry> {
        let mut out = Vec::new();
        for host in config.get_hosts() {
            if host.criteria.is_some() {
                continue;
            }
            let patterns: Vec<String> = host.pattern.iter().map(|c| c.pattern.clone()).collect();
            if patterns.is_empty() {
                continue;
            }
            for pattern in &patterns {
                if pattern == "*" {
                    continue;
                }
                let params = config.query(pattern);
                let (draft, warnings, import_allowed) = params_to_draft(&params, pattern);
                let label = pattern.clone();
                let profile_name = sanitize_profile_name(pattern);
                out.push(SshConfigImportEntry {
                    label: label.clone(),
                    patterns: vec![label],
                    draft,
                    profile_name,
                    warnings,
                    import_allowed,
                });
            }
        }
        out
    }
}

fn sanitize_profile_name(pattern: &str) -> String {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        "imported-host".into()
    } else {
        trimmed.to_string()
    }
}

fn params_to_draft(
    params: &ssh2_config::HostParams,
    query_host: &str,
) -> (SshTransportConfig, Vec<ImportWarning>, bool) {
    let mut warnings = Vec::new();
    let mut import_allowed = true;

    if let Some(cmd) = &params.proxy_command {
        warnings.push(ImportWarning {
            severity: ImportWarningSeverity::Risk,
            message: format!(
                "ProxyCommand is present (`{cmd}`) and is never executed by WheelTerm; configure ProxyJump instead."
            ),
        });
        import_allowed = false;
    }

    for (keyword, args) in params
        .unsupported_fields
        .iter()
        .chain(params.ignored_fields.iter())
    {
        warnings.push(ImportWarning {
            severity: ImportWarningSeverity::Risk,
            message: format!(
                "Unsupported or ignored ssh_config keyword `{keyword}` with args {:?}; review before connecting.",
                args
            ),
        });
    }

    if matches!(params.forward_agent, Some(ForwardAgent::Yes)) {
        warnings.push(ImportWarning {
            severity: ImportWarningSeverity::Security,
            message:
                "ForwardAgent=yes allows remote servers to use your local SSH agent — enable only if you trust the host."
                    .into(),
        });
    }

    let host = params
        .host_name
        .clone()
        .unwrap_or_else(|| query_host.to_string());
    let port = params.port.unwrap_or(22);
    let username = params.user.clone().unwrap_or_default();

    let mut tunnels = Vec::new();
    for fwd in &params.local_forward {
        if let Some(rule) = map_local_forward(fwd) {
            tunnels.push(rule);
        }
    }
    for fwd in &params.remote_forward {
        if let Some(rule) = map_remote_forward(fwd) {
            tunnels.push(rule);
        } else {
            warnings.push(ImportWarning {
                severity: ImportWarningSeverity::Info,
                message: format!("Skipped unsupported RemoteForward: {fwd}"),
            });
        }
    }
    for listen in &params.dynamic_forward {
        if let Some(rule) = map_dynamic_forward(listen) {
            tunnels.push(rule);
        }
    }

    let proxy_jump = params
        .proxy_jump
        .clone()
        .unwrap_or_default()
        .into_iter()
        .flat_map(|spec| parse_proxy_jump_spec(&spec))
        .collect();

    let identity_path = params
        .identity_file
        .as_ref()
        .and_then(|v| v.first())
        .map(|p| p.to_string_lossy().into_owned());

    let agent_forwarding = matches!(params.forward_agent, Some(ForwardAgent::Yes));

    let draft = SshTransportConfig {
        host,
        port,
        username,
        private_key_path: identity_path,
        tunnels,
        strict_host_key_checking: params
            .strict_host_key_checking
            .map(|v| {
                matches!(
                    v,
                    ssh2_config::StrictHostKeyChecking::Yes
                        | ssh2_config::StrictHostKeyChecking::Ask
                )
            })
            .unwrap_or(true),
        agent_forwarding,
        use_ssh_agent: false,
        proxy_jump,
        ..Default::default()
    };

    (draft, warnings, import_allowed)
}

/// Parse a comma-separated `ProxyJump`-style hop list (`user@host:port`, …).
pub fn parse_proxy_jump_spec(spec: &str) -> Vec<SshProxyHop> {
    spec.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_single_jump)
        .collect()
}

fn parse_single_jump(spec: &str) -> SshProxyHop {
    if spec.starts_with('[') {
        if let Some(end) = spec.find(']') {
            let host = spec[1..end].to_string();
            let rest = spec[end + 1..].trim_start_matches(':');
            let port = rest.parse().unwrap_or(22);
            return SshProxyHop {
                host,
                port,
                username: None,
            };
        }
    }
    if let Some((user, hostpart)) = spec.split_once('@') {
        if let Some((host, port)) = hostpart.rsplit_once(':') {
            if let Ok(p) = port.parse::<u16>() {
                return SshProxyHop {
                    host: host.into(),
                    port: p,
                    username: Some(user.into()),
                };
            }
        }
        return SshProxyHop {
            host: hostpart.into(),
            port: 22,
            username: Some(user.into()),
        };
    }
    if let Some((host, port)) = spec.rsplit_once(':') {
        if let Ok(p) = port.parse::<u16>() {
            return SshProxyHop {
                host: host.into(),
                port: p,
                username: None,
            };
        }
    }
    SshProxyHop {
        host: spec.into(),
        port: 22,
        username: None,
    }
}

fn map_local_forward(fwd: &ssh2_config::LocalForward) -> Option<TunnelRule> {
    let (bind_host, bind_port) = listen_endpoint(&fwd.listen)?;
    let (target_host, target_port) = dest_host_port(&fwd.destination)?;
    Some(TunnelRule::Local(wheelterm_core::LocalTunnel {
        bind_host,
        bind_port,
        target_host,
        target_port,
    }))
}

fn map_remote_forward(fwd: &ssh2_config::RemoteForward) -> Option<TunnelRule> {
    let dest = fwd.destination.as_ref()?;
    let (target_host, target_port) = dest_host_port(dest)?;
    let (bind_host, bind_port) = listen_endpoint(&fwd.listen)?;
    Some(TunnelRule::Remote(wheelterm_core::RemoteTunnel {
        bind_host,
        bind_port,
        target_host,
        target_port,
    }))
}

fn map_dynamic_forward(listen: &ForwardListen) -> Option<TunnelRule> {
    let (bind_host, bind_port) = listen_endpoint(listen)?;
    Some(TunnelRule::Dynamic(wheelterm_core::DynamicTunnel {
        bind_host,
        bind_port,
    }))
}

fn listen_endpoint(listen: &ForwardListen) -> Option<(String, u16)> {
    match listen {
        ForwardListen::Port(port) => Some(("127.0.0.1".into(), *port)),
        ForwardListen::Host { host, port } => {
            let bind = if host.is_empty() {
                "127.0.0.1".into()
            } else {
                host.clone()
            };
            Some((bind, *port))
        }
        ForwardListen::UnixSocket(_) => None,
    }
}

fn dest_host_port(dest: &ForwardDestination) -> Option<(String, u16)> {
    match dest {
        ForwardDestination::Host { host, port } => Some((host.clone(), *port)),
        ForwardDestination::UnixSocket(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ssh2_config::ParseRule;
    use std::io::Cursor;

    #[test]
    fn proxy_command_blocks_auto_import() {
        let cfg = r#"
Host risky
    HostName example.com
    ProxyCommand ssh -W %h:%p gateway
"#;
        let mut reader = Cursor::new(cfg.as_bytes());
        let parsed = SshConfig::default()
            .parse(&mut reader, ParseRule::ALLOW_UNKNOWN_FIELDS)
            .unwrap();
        let entries = SshConfigImporter::entries_from_config(&parsed);
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].import_allowed);
        assert!(entries[0]
            .warnings
            .iter()
            .any(|w| w.message.contains("ProxyCommand")));
    }

    #[test]
    fn forward_agent_security_reminder() {
        let cfg = r#"
Host agent
    HostName host
    ForwardAgent yes
"#;
        let mut reader = Cursor::new(cfg.as_bytes());
        let parsed = SshConfig::default()
            .parse(&mut reader, ParseRule::ALLOW_UNKNOWN_FIELDS)
            .unwrap();
        let entries = SshConfigImporter::entries_from_config(&parsed);
        assert!(entries[0].draft.agent_forwarding);
        assert!(entries[0]
            .warnings
            .iter()
            .any(|w| w.severity == ImportWarningSeverity::Security));
    }

    #[test]
    fn parses_proxy_jump_chain() {
        let cfg = r#"
Host target
    HostName final.example
    ProxyJump jump1:2222,jump2
"#;
        let mut reader = Cursor::new(cfg.as_bytes());
        let parsed = SshConfig::default()
            .parse(&mut reader, ParseRule::ALLOW_UNKNOWN_FIELDS)
            .unwrap();
        let entries = SshConfigImporter::entries_from_config(&parsed);
        assert_eq!(entries[0].draft.proxy_jump.len(), 2);
        assert_eq!(entries[0].draft.proxy_jump[0].port, 2222);
    }

    #[test]
    fn unknown_keyword_warning() {
        let cfg = r#"
Host x
    HostName h
    TotallyUnknownOption yes
"#;
        let mut reader = Cursor::new(cfg.as_bytes());
        let parsed = SshConfig::default()
            .parse(&mut reader, ParseRule::ALLOW_UNKNOWN_FIELDS)
            .unwrap();
        let entries = SshConfigImporter::entries_from_config(&parsed);
        assert!(entries[0]
            .warnings
            .iter()
            .any(|w| w.message.contains("TotallyUnknownOption")));
    }
}
