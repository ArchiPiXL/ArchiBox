//! Error types shared across `clean-port` parsers and pipelines.

use core::fmt;

/// Convenience result alias for binary parsing operations.
pub type ParseResult<T> = Result<T, ParseError>;

/// Structured failure returned when parsing binary formats or containers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Input ended before the expected field or slice.
    UnexpectedEof {
        /// Byte offset where the read started.
        offset: usize,
        /// Number of bytes required.
        needed: usize,
    },
    /// Magic signature did not match the expected format.
    BadMagic {
        /// Human-readable expected signature label.
        expected: &'static str,
    },
    /// Structural invariant violated (invalid version, count, or bounds).
    Malformed(&'static str),
    /// Compressed stream could not be inflated or size mismatched.
    DecompressFailed(&'static str),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof { offset, needed } => {
                write!(f, "unexpected EOF at {offset:#x} (needed {needed} bytes)")
            }
            Self::BadMagic { expected } => write!(f, "invalid magic (expected {expected})"),
            Self::Malformed(reason) => write!(f, "malformed input: {reason}"),
            Self::DecompressFailed(reason) => write!(f, "decompression failed: {reason}"),
        }
    }
}

impl std::error::Error for ParseError {}
