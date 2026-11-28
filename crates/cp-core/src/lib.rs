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
    use super::{ParseError, content_hash, hash_hex};

    #[test]
    fn hashes_deterministically() {
        let first = content_hash(b"clean-port");
        let second = content_hash(b"clean-port");
        let other = content_hash(b"other-input");
        assert_eq!(first, second);
        assert_ne!(first, other);
        assert_ne!(first, [0; 32]);
        assert_ne!(first, [1; 32]);
        assert_eq!(hash_hex(&first).len(), 64);

        let eof = ParseError::UnexpectedEof {
            offset: 4,
            needed: 8,
        };
        assert!(eof.to_string().contains("EOF"));
        assert!(
            ParseError::BadMagic { expected: "DXBC" }
                .to_string()
                .contains("DXBC")
        );
        assert!(ParseError::Malformed("bad").to_string().contains("bad"));
        assert!(ParseError::DecompressFailed("zlib").to_string().contains("zlib"));
    }
}
