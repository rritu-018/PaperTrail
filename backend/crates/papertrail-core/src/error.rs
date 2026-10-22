use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid value: {0}")]
    InvalidValue(String),
    #[error("invalid state transition from {from} to {to}")]
    InvalidTransition {
        from: &'static str,
        to: &'static str,
    },
    #[error("approval blocked: {0}")]
    ApprovalBlocked(String),
    #[error("invalid file: {0}")]
    InvalidFile(String),
    #[error("unsupported file type: {0}")]
    UnsupportedFileType(String),
}

impl DomainError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidValue(_) => "invalid_value",
            Self::InvalidTransition { .. } => "invalid_state_transition",
            Self::ApprovalBlocked(_) => "approval_blocked",
            Self::InvalidFile(_) => "invalid_file",
            Self::UnsupportedFileType(_) => "unsupported_file_type",
        }
    }
}
