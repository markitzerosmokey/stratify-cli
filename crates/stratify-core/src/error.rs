use serde::Serialize;
use thiserror::Error;

/// Domain errors returned by `stratify-core`.
///
/// Designed to serialize cleanly to JSON so AI agents receive structured,
/// self-correcting error diagnostics on `stderr` or MCP `isError` responses.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum StratifyError {
    #[error("invalid value for '{field}' ({value}): {message} (expected: {expected})")]
    InvalidInput {
        field: String,
        value: String,
        expected: String,
        message: String,
    },

    #[error("unknown score '{id}'; run `stratify list` to see available scores")]
    UnknownScore { id: String },
}

impl StratifyError {
    pub fn invalid_input(
        field: impl Into<String>,
        value: impl Into<String>,
        expected: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::InvalidInput {
            field: field.into(),
            value: value.into(),
            expected: expected.into(),
            message: message.into(),
        }
    }
}
