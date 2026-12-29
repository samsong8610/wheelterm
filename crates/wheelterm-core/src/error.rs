use thiserror::Error;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("provider not registered: {0}")]
    ProviderNotRegistered(String),
    #[error("duplicate provider: {0}")]
    DuplicateProvider(String),
    #[error("invalid profile: {0}")]
    InvalidProfile(String),
    #[error("session error: {0}")]
    Session(String),
    #[error("operation not supported: {0}")]
    NotSupported(String),
    #[error("transport error: {0}")]
    Transport(String),
    #[error("authentication error: {0}")]
    Auth(String),
    #[error("unknown SSH host key (SHA256:{fingerprint_sha256}); user confirmation required")]
    UnknownSshHost { fingerprint_sha256: String },
    #[error("SSH host key changed for {host}:{port}; connection blocked")]
    SshHostKeyChanged { host: String, port: u16 },
    #[error("storage error: {0}")]
    Storage(String),
    #[error("vault is locked")]
    VaultLocked,
    #[error("invalid vault passphrase")]
    InvalidVaultPassphrase,
}
