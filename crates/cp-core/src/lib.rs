//! Shared core primitives for `clean-port`.
//!
//! Provides zero-panic little-endian binary readers, content hashing, and
//! foundational error types used across all workspace crates.

pub mod bytes;
pub mod error;

pub use error::{ParseError, ParseResult};

/// Computes a deterministic 32-byte BLAKE3 digest of `data`.
#[must_use]
pub fn content_hash(data: &[u8]) -> [u8; 32] {
    *blake3::hash(data).as_bytes()
}

/// Formats a 32-byte digest as lowercase hexadecimal.
#[must_use]
pub fn hash_hex(digest: &[u8; 32]) -> String {
    blake3::Hash::from_bytes(*digest).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::{content_hash, hash_hex};

    #[test]
    fn hashes_deterministically() {
        let first = content_hash(b"clean-port");
        let second = content_hash(b"clean-port");
        assert_eq!(first, second);
        assert_eq!(hash_hex(&first).len(), 64);
    }
}
