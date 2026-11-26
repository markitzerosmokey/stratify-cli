use serde::Serialize;
use thiserror::Error;

/// Describes a single required clinical field that was omitted or null.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissingFieldSpec {
    pub field: String,
    pub expected: String,
}

/// Domain errors returned by `stratify-core`.
///
/// Designed to serialize cleanly to JSON so clinicians and AI agents receive
/// structured, self-correcting error diagnostics on `stderr` or MCP `isError` responses.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum StratifyError {
    #[error("{message}")]
    MissingFields {
        score_id: String,
        missing: Vec<MissingFieldSpec>,
        message: String,
    },

    #[error("invalid value for '{field}' ({value}): {message} (expected: {expected})")]
    InvalidInput {
        field: String,
        value: String,
        expected: String,
        message: String,
    },

    #[error("unknown score '{id}'")]
    UnknownScore { id: String },
}

impl StratifyError {
    pub fn missing_fields(score_id: impl Into<String>, missing: Vec<MissingFieldSpec>) -> Self {
        let score_id = score_id.into();
        let names = missing
            .iter()
            .map(|m| m.field.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let message = format!(
            "missing required clinical fields for '{score_id}': {names}; clinical inputs are never defaulted"
        );
        Self::MissingFields {
            score_id,
            missing,
            message,
        }
    }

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
