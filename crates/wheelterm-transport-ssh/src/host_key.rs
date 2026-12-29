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
    fn approve_unknown_host(&self, host: &str, port: u16, fingerprint: &str) -> bool {
        warn!(%host, %port, %fingerprint, "rejecting unknown SSH host key");
        false
    }
}

/// Result of inspecting a server host key against the store (no learning).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnownHostVerdict {
    Trusted,
    Unknown { fingerprint_sha256: String },
    KeyChanged { line: usize },
}

/// Path to a `known_hosts` file (injectable for tests).
#[derive(Debug, Clone)]
pub struct KnownHostsStore {
    pub path: PathBuf,
}

impl KnownHostsStore {
    pub fn user_default() -> Self {
        let path = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join(".ssh").join("known_hosts"))
            .unwrap_or_else(|| PathBuf::from(".wheelterm_known_hosts"));
        Self { path }
    }

    pub fn with_path(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn ensure_parent(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct KnownHostsPolicy {
    pub store: KnownHostsStore,
    pub verifier: Arc<dyn HostKeyVerifier>,
    pub learn_on_approve: bool,
}

impl KnownHostsPolicy {
    pub fn with_default_path(verifier: Arc<dyn HostKeyVerifier>) -> Self {
        Self {
            store: KnownHostsStore::user_default(),
            verifier,
            learn_on_approve: true,
        }
    }

    pub fn path(&self) -> &Path {
        &self.store.path
    }

    pub fn inspect(
        &self,
        host: &str,
        port: u16,
        key: &PublicKey,
    ) -> Result<KnownHostVerdict, keys::Error> {
        match keys::check_known_hosts_path(host, port, key, &self.store.path) {
            Ok(true) => Ok(KnownHostVerdict::Trusted),
            Ok(false) => Ok(KnownHostVerdict::Unknown {
                fingerprint_sha256: fingerprint_sha256(key),
            }),
            Err(keys::Error::KeyChanged { line }) => Ok(KnownHostVerdict::KeyChanged { line }),
            Err(err) => Err(err),
        }
    }

    pub fn learn(&self, host: &str, port: u16, key: &PublicKey) -> Result<(), keys::Error> {
        let _ = self.store.ensure_parent();
        learn_known_hosts_path(host, port, key, &self.store.path)
    }

    /// Handshake path: trust known hosts; unknown hosts require verifier approval before learning.
    pub fn check(&self, host: &str, port: u16, key: &PublicKey) -> Result<bool, keys::Error> {
        match self.inspect(host, port, key)? {
            KnownHostVerdict::Trusted => Ok(true),
            KnownHostVerdict::Unknown { fingerprint_sha256 } => {
                let approved = self
                    .verifier
                    .approve_unknown_host(host, port, &fingerprint_sha256);
                if approved && self.learn_on_approve {
                    if let Err(err) = self.learn(host, port, key) {
                        warn!(?err, "failed to learn known_hosts entry");
                    }
                }
                Ok(approved)
            }
            KnownHostVerdict::KeyChanged { line } => {
                warn!(%host, %port, line, "SSH host key changed — connection blocked");
                Ok(false)
            }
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
        store: KnownHostsStore::with_path(file),
        verifier: Arc::new(TrustUnknownHostVerifier),
        learn_on_approve: true,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use russh::keys::ssh_key::Algorithm;
    use russh::keys::PrivateKey;
    use tempfile::TempDir;

    use super::*;

    struct ApproveOnce {
        approved: std::sync::atomic::AtomicBool,
    }

    impl HostKeyVerifier for ApproveOnce {
        fn approve_unknown_host(&self, _: &str, _: u16, _: &str) -> bool {
            !self
                .approved
                .swap(true, std::sync::atomic::Ordering::SeqCst)
        }
    }

    fn host_key() -> PublicKey {
        PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519)
            .unwrap()
            .public_key()
            .clone()
    }

    #[test]
    fn trusted_known_host() {
        let dir = TempDir::new().unwrap();
        let policy = test_known_hosts_path(dir.path());
        let key = host_key();
        policy.learn("example.com", 22, &key).unwrap();
        assert_eq!(
            policy.inspect("example.com", 22, &key).unwrap(),
            KnownHostVerdict::Trusted
        );
        assert!(policy.check("example.com", 22, &key).unwrap());
    }

    #[test]
    fn unknown_host_returns_fingerprint_and_learns_on_approval() {
        let dir = TempDir::new().unwrap();
        let policy = KnownHostsPolicy {
            store: KnownHostsStore::with_path(dir.path().join("known_hosts")),
            verifier: Arc::new(ApproveOnce {
                approved: std::sync::atomic::AtomicBool::new(false),
            }),
            learn_on_approve: true,
        };
        let key = host_key();
        let fp = fingerprint_sha256(&key);
        match policy.inspect("new.host", 22, &key).unwrap() {
            KnownHostVerdict::Unknown { fingerprint_sha256 } => assert_eq!(fingerprint_sha256, fp),
            other => panic!("expected unknown, got {other:?}"),
        }
        assert!(policy.check("new.host", 22, &key).unwrap());
        assert_eq!(
            policy.inspect("new.host", 22, &key).unwrap(),
            KnownHostVerdict::Trusted
        );
    }

    #[test]
    fn key_changed_hard_blocked() {
        let dir = TempDir::new().unwrap();
        let policy = test_known_hosts_path(dir.path());
        let key_a = host_key();
        let key_b = host_key();
        policy.learn("host", 22, &key_b).unwrap();
        let verdict = policy.inspect("host", 22, &key_a).unwrap();
        assert!(matches!(verdict, KnownHostVerdict::KeyChanged { .. }));
        assert!(!policy.check("host", 22, &key_a).unwrap());
    }
}
