//! Content-addressed on-disk SPIR-V cache keyed by BLAKE3.
//!
//! Atomic `.tmp` -> rename writes ensure parallel compilation workers never
//! observe partial shader files.

mod blacklist;

pub use blacklist::BadCache;

use cp_core::{content_hash, hash_hex};
use std::fs;
use std::io;
use std::path::PathBuf;

/// Deterministic 32-byte cache key derived from shader bytes and compiler profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheKey([u8; 32]);

impl CacheKey {
    /// Computes a key from raw GFX10 bytes, wave-mode tag, and compiler revision.
    #[must_use]
    pub fn compute(code: &[u8], profile_tag: &str, compiler_rev: &str) -> Self {
        let mut buf = Vec::with_capacity(code.len() + profile_tag.len() + compiler_rev.len() + 2);
        buf.extend_from_slice(profile_tag.as_bytes());
        buf.push(0);
        buf.extend_from_slice(compiler_rev.as_bytes());
        buf.push(0);
        buf.extend_from_slice(code);
        Self(content_hash(&buf))
    }

    /// Lowercase hex representation used for sharded cache filenames.
    #[must_use]
    pub fn hex(&self) -> String {
        hash_hex(&self.0)
    }
}

/// Persistent on-disk cache storing validated SPIR-V word streams.
#[derive(Debug, Clone)]
pub struct SpirvCache {
    root: PathBuf,
}

impl SpirvCache {
    /// Creates a cache handle rooted at `root`.
    #[must_use]
    pub const fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Looks up a cached SPIR-V word stream by `key`.
    #[must_use]
    pub fn get(&self, key: CacheKey) -> Option<Vec<u32>> {
        let bytes = fs::read(self.entry_path(key)).ok()?;
        if !bytes.len().is_multiple_of(4) {
            return None;
        }
        let words = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&chunk| u32::from_le_bytes(chunk))
            .collect();
        Some(words)
    }

    /// Atomically stores `words` under `key`.
    ///
    /// # Errors
    /// Returns an I/O error if directories cannot be created or written.
    pub fn put(&self, key: CacheKey, words: &[u32]) -> io::Result<()> {
        let final_path = self.entry_path(key);
        if let Some(parent) = final_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp_path = final_path.with_extension(format!("{}.tmp", std::process::id()));
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        fs::write(&tmp_path, bytes)?;
        fs::rename(&tmp_path, &final_path)
    }

    fn entry_path(&self, key: CacheKey) -> PathBuf {
        let hex = key.hex();
        self.root.join(&hex[..2]).join(format!("{hex}.spv"))
    }
}
