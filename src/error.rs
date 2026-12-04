//! Error types for the Laneful SDK.

use thiserror::Error;

/// Errors that can occur when using the Laneful SDK.
#[derive(Debug, Error)]
pub enum LanefulError {
    /// HTTP request failed.
    #[error("HTTP request failed: {0}")]
    HttpError(#[from] reqwest::Error),

    /// API returned an error response. `status` is the HTTP status code (e.g. 400, 429, 503);
    /// a 408 on send means some emails may already have been accepted, so retry with the same
    /// idempotency key.
    #[error("API error: {message}")]
    ApiError { status: u16, message: String },

    /// Invalid configuration.
    #[error("Invalid configuration: {0}")]
    ConfigError(String),

    /// Email validation failed.
    #[error("Validation error: {0}")]
    ValidationError(String),

    /// Failed to parse an API response.
    #[error("failed to parse response: {0}")]
    ParseError(#[from] serde_json::Error),
}

/// Result type alias for Laneful operations.
pub type Result<T> = std::result::Result<T, LanefulError>;
