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
}
