//! Structured error types and Tauri IPC error serialization.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Machine-readable error codes matching `SCHEMA_CONTRACT.md` §1.8 / §2.8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppErrorCode {
    IoError,
    InvalidZip,
    MissingPart,
    MalformedOoxml,
    UnsupportedSchema,
    ValidationError,
    InternalError,
}

/// Wire payload serialized across Tauri IPC when a command returns `Err(AppError)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppErrorPayload {
    pub code: AppErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

/// Domain error type returned by Kaghaz Rust modules and Tauri commands.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("I/O error: {message}")]
    Io {
        message: String,
        details: Option<String>,
    },

    #[error("Invalid .docx ZIP archive: {message}")]
    InvalidZip {
        message: String,
        details: Option<String>,
    },

    #[error("Missing required OOXML part: {message}")]
    MissingPart {
        message: String,
        details: Option<String>,
    },

    #[error("Malformed OOXML content: {message}")]
    MalformedOoxml {
        message: String,
        details: Option<String>,
    },

    #[error("Unsupported AST schema version: {message}")]
    UnsupportedSchema {
        message: String,
        details: Option<String>,
    },

    #[error("Document validation error: {message}")]
    Validation {
        message: String,
        details: Option<String>,
    },

    #[error("Internal error: {message}")]
    Internal {
        message: String,
        details: Option<String>,
    },
}

impl AppError {
    pub fn io(message: impl Into<String>) -> Self {
        Self::Io {
            message: message.into(),
            details: None,
        }
    }

    pub fn io_with_details(message: impl Into<String>, details: impl Into<String>) -> Self {
        Self::Io {
            message: message.into(),
            details: Some(details.into()),
        }
    }

    pub fn invalid_zip(message: impl Into<String>) -> Self {
        Self::InvalidZip {
            message: message.into(),
            details: None,
        }
    }

    pub fn invalid_zip_with_details(
        message: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self::InvalidZip {
            message: message.into(),
            details: Some(details.into()),
        }
    }

    pub fn missing_part(message: impl Into<String>) -> Self {
        Self::MissingPart {
            message: message.into(),
            details: None,
        }
    }

    pub fn missing_part_with_details(
        message: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self::MissingPart {
            message: message.into(),
            details: Some(details.into()),
        }
    }

    pub fn malformed_ooxml(message: impl Into<String>) -> Self {
        Self::MalformedOoxml {
            message: message.into(),
            details: None,
        }
    }

    pub fn malformed_ooxml_with_details(
        message: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self::MalformedOoxml {
            message: message.into(),
            details: Some(details.into()),
        }
    }

    pub fn unsupported_schema(message: impl Into<String>) -> Self {
        Self::UnsupportedSchema {
            message: message.into(),
            details: None,
        }
    }

    pub fn unsupported_schema_with_details(
        message: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self::UnsupportedSchema {
            message: message.into(),
            details: Some(details.into()),
        }
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            message: message.into(),
            details: None,
        }
    }

    pub fn validation_with_details(
        message: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self::Validation {
            message: message.into(),
            details: Some(details.into()),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal {
            message: message.into(),
            details: None,
        }
    }

    pub fn internal_with_details(
        message: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self::Internal {
            message: message.into(),
            details: Some(details.into()),
        }
    }

    /// Returns the stable machine-readable `AppErrorCode` for this error.
    pub fn code(&self) -> AppErrorCode {
        match self {
            Self::Io { .. } => AppErrorCode::IoError,
            Self::InvalidZip { .. } => AppErrorCode::InvalidZip,
            Self::MissingPart { .. } => AppErrorCode::MissingPart,
            Self::MalformedOoxml { .. } => AppErrorCode::MalformedOoxml,
            Self::UnsupportedSchema { .. } => AppErrorCode::UnsupportedSchema,
            Self::Validation { .. } => AppErrorCode::ValidationError,
            Self::Internal { .. } => AppErrorCode::InternalError,
        }
    }

    /// Converts the error into its structured IPC payload.
    pub fn to_payload(&self) -> AppErrorPayload {
        let (message, details) = match self {
            Self::Io { message, details }
            | Self::InvalidZip { message, details }
            | Self::MissingPart { message, details }
            | Self::MalformedOoxml { message, details }
            | Self::UnsupportedSchema { message, details }
            | Self::Validation { message, details }
            | Self::Internal { message, details } => (message.clone(), details.clone()),
        };

        AppErrorPayload {
            code: self.code(),
            message,
            details,
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.to_payload().serialize(serializer)
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        Self::io_with_details("Filesystem operation failed", err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn serializes_error_payload_without_details_when_none() {
        let err = AppError::missing_part("word/document.xml not found");
        let val = serde_json::to_value(&err).expect("AppError should serialize");

        assert_eq!(
            val,
            serde_json::json!({
                "code": "MISSING_PART",
                "message": "word/document.xml not found"
            })
        );
    }

    #[test]
    fn serializes_error_payload_with_details_when_present() {
        let err = AppError::validation_with_details(
            "Invalid heading level",
            "Heading level 7 exceeds maximum 6",
        );
        let val = serde_json::to_value(&err).expect("AppError should serialize");

        assert_eq!(
            val,
            serde_json::json!({
                "code": "VALIDATION_ERROR",
                "message": "Invalid heading level",
                "details": "Heading level 7 exceeds maximum 6"
            })
        );
    }

    #[test]
    fn maps_all_error_codes_correctly() {
        assert_eq!(AppError::io("x").code(), AppErrorCode::IoError);
        assert_eq!(AppError::invalid_zip("x").code(), AppErrorCode::InvalidZip);
        assert_eq!(AppError::missing_part("x").code(), AppErrorCode::MissingPart);
        assert_eq!(
            AppError::malformed_ooxml("x").code(),
            AppErrorCode::MalformedOoxml
        );
        assert_eq!(
            AppError::unsupported_schema("x").code(),
            AppErrorCode::UnsupportedSchema
        );
        assert_eq!(
            AppError::validation("x").code(),
            AppErrorCode::ValidationError
        );
        assert_eq!(AppError::internal("x").code(), AppErrorCode::InternalError);
    }
}
