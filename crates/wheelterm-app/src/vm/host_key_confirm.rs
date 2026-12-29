//! SSH host-key fingerprint confirmation (unknown / key-changed).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use wheelterm_core::CoreError;
use wheelterm_transport_ssh::HostKeyVerifier;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostKeyModal {
    None,
    Unknown {
        host: String,
        port: u16,
        fingerprint_sha256: String,
    },
    KeyChanged {
        host: String,
        port: u16,
        line: Option<usize>,
    },
}

#[derive(Clone)]
pub struct HostKeyConfirmController {
    pub modal: HostKeyModal,
    approved_fingerprints: Arc<Mutex<HashSet<String>>>,
}

impl Default for HostKeyConfirmController {
    fn default() -> Self {
        Self {
            modal: HostKeyModal::None,
            approved_fingerprints: Arc::new(Mutex::new(HashSet::new())),
        }
    }
}

impl HostKeyConfirmController {
    pub fn map_connect_error(&mut self, err: CoreError) -> HostKeyAction {
        match err {
            CoreError::UnknownSshHost { fingerprint_sha256 } => {
                self.modal = HostKeyModal::Unknown {
                    host: String::new(),
                    port: 22,
                    fingerprint_sha256: fingerprint_sha256.clone(),
                };
                HostKeyAction::ShowUnknown { fingerprint_sha256 }
            }
            CoreError::SshHostKeyChanged { host, port } => {
                self.modal = HostKeyModal::KeyChanged {
                    host: host.clone(),
                    port,
                    line: None,
                };
                HostKeyAction::BlockWithWarning { host, port }
            }
            other => HostKeyAction::Fail(other.to_string()),
        }
    }

    pub fn present_unknown(&mut self, host: &str, port: u16, fingerprint_sha256: &str) {
        self.modal = HostKeyModal::Unknown {
            host: host.to_string(),
            port,
            fingerprint_sha256: fingerprint_sha256.to_string(),
        };
    }

    pub fn approve_current(&mut self) -> bool {
        match std::mem::replace(&mut self.modal, HostKeyModal::None) {
            HostKeyModal::Unknown {
                fingerprint_sha256, ..
            } => {
                self.approved_fingerprints
                    .lock()
                    .expect("lock")
                    .insert(fingerprint_sha256);
                true
            }
            _ => false,
        }
    }

    pub fn dismiss(&mut self) {
        self.modal = HostKeyModal::None;
    }

    pub fn is_fingerprint_approved(&self, fingerprint: &str) -> bool {
        self.approved_fingerprints
            .lock()
            .expect("lock")
            .contains(fingerprint)
    }

    pub fn approved_set(&self) -> Arc<Mutex<HashSet<String>>> {
        self.approved_fingerprints.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostKeyAction {
    ShowUnknown { fingerprint_sha256: String },
    BlockWithWarning { host: String, port: u16 },
    Fail(String),
}

/// Verifier wired to UI-approved fingerprints (learn-on-approve via [`KnownHostsPolicy`]).
#[derive(Clone)]
pub struct ApprovedFingerprintVerifier {
    approved: Arc<Mutex<HashSet<String>>>,
}

impl ApprovedFingerprintVerifier {
    pub fn new(approved: Arc<Mutex<HashSet<String>>>) -> Self {
        Self { approved }
    }
}

impl HostKeyVerifier for ApprovedFingerprintVerifier {
    fn approve_unknown_host(&self, _host: &str, _port: u16, fingerprint_sha256: &str) -> bool {
        self.approved
            .lock()
            .expect("lock")
            .contains(fingerprint_sha256)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_then_approve() {
        let mut ctrl = HostKeyConfirmController::default();
        let action = ctrl.map_connect_error(CoreError::UnknownSshHost {
            fingerprint_sha256: "abc".into(),
        });
        assert!(matches!(action, HostKeyAction::ShowUnknown { .. }));
        assert!(ctrl.approve_current());
        assert!(ctrl.is_fingerprint_approved("abc"));
    }

    #[test]
    fn key_changed_blocks() {
        let mut ctrl = HostKeyConfirmController::default();
        let action = ctrl.map_connect_error(CoreError::SshHostKeyChanged {
            host: "h".into(),
            port: 22,
        });
        assert!(matches!(action, HostKeyAction::BlockWithWarning { .. }));
        assert!(!ctrl.approve_current());
    }

    #[test]
    fn verifier_uses_approved_set() {
        let ctrl = HostKeyConfirmController::default();
        ctrl.approved_fingerprints
            .lock()
            .unwrap()
            .insert("fp".into());
        let v = ApprovedFingerprintVerifier::new(ctrl.approved_set());
        assert!(v.approve_unknown_host("h", 22, "fp"));
        assert!(!v.approve_unknown_host("h", 22, "other"));
    }
}
