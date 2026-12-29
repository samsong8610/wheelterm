//! Host key verification helpers (`known_hosts` + explicit callback).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use russh::keys::known_hosts::learn_known_hosts_path;
use russh::keys::{self, PublicKey};
use tracing::warn;

/// Called when the host is not present in `known_hosts`.
pub trait HostKeyVerifier: Send + Sync {
    fn approve_unknown_host(&self, host: &str, port: u16, fingerprint_sha256: &str) -> bool;
}

/// Always approves unknown keys (integration tests only).
#[derive(Debug, Default)]
pub struct TrustUnknownHostVerifier;

impl HostKeyVerifier for TrustUnknownHostVerifier {
    fn approve_unknown_host(&self, _: &str, _: u16, _: &str) -> bool {
        true
    }
}

/// Rejects hosts that are not already trusted.
#[derive(Debug, Default)]
pub struct StrictHostKeyVerifier;

impl HostKeyVerifier for StrictHostKeyVerifier {
    fn approve_unknown_host(&self, host: &str, port: u16, _: &str) -> bool {
        warn!(%host, %port, "rejecting unknown SSH host key");
        false
    }
}

#[derive(Clone)]
pub struct KnownHostsPolicy {
    pub path: PathBuf,
    pub verifier: Arc<dyn HostKeyVerifier>,
    pub learn_on_approve: bool,
}

impl KnownHostsPolicy {
    pub fn with_default_path(verifier: Arc<dyn HostKeyVerifier>) -> Self {
        let path = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".ssh").join("known_hosts"))
            .unwrap_or_else(|| PathBuf::from(".wheelterm_known_hosts"));
        Self {
            path,
            verifier,
            learn_on_approve: true,
        }
    }

    pub fn check(&self, host: &str, port: u16, key: &PublicKey) -> Result<bool, keys::Error> {
        match keys::check_known_hosts_path(host, port, key, &self.path) {
            Ok(true) => Ok(true),
            Ok(false) => {
                let fp = fingerprint_sha256(key);
                let approved = self.verifier.approve_unknown_host(host, port, &fp);
                if approved && self.learn_on_approve {
                    if let Err(err) = learn_known_hosts_path(host, port, key, &self.path) {
                        warn!(?err, "failed to learn known_hosts entry");
                    }
                }
                Ok(approved)
            }
            Err(keys::Error::KeyChanged { line }) => {
                warn!(%host, %port, line, "SSH host key changed — connection blocked");
                Ok(false)
            }
            Err(err) => Err(err),
        }
    }
}

pub fn fingerprint_sha256(key: &PublicKey) -> String {
    key.fingerprint(keys::HashAlg::Sha256).to_string()
}

pub fn test_known_hosts_path(path: &Path) -> KnownHostsPolicy {
    let file = path.join("known_hosts");
    std::fs::write(&file, "").ok();
    KnownHostsPolicy {
        path: file,
        verifier: Arc::new(TrustUnknownHostVerifier),
        learn_on_approve: true,
    }
}
