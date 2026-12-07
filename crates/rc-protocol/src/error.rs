use thiserror::Error;

/// Errors returned during protocol encoding, decoding, or validation.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("invalid protocol magic header")]
    InvalidMagic,
    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u8),
    #[error("control frame exceeds maximum size ({size} > {max} bytes)")]
    FrameTooLarge { size: usize, max: usize },
    #[error("truncated buffer: expected at least {expected} bytes, got {actual}")]
    Truncated { expected: usize, actual: usize },
    #[error("invalid pointer mode byte: {0}")]
    InvalidPointerMode(u8),
    #[error("serialization error: {0}")]
    Codec(String),
}
