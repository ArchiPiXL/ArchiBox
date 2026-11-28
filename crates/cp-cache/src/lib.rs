//! Content-addressed on-disk SPIR-V cache keyed by BLAKE3.
//!
//! Atomic `.tmp` -> rename writes (with PID + atomic counter) ensure parallel
//! compilation workers never observe partial shader files or collide on temp names.

mod blacklist;

pub use blacklist::BadCache;

use cp_core::{content_hash, hash_hex};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const SPIRV_MAGIC: u32 = 0x0723_0203;
const SPIRV_MIN_WORDS: usize = 5;

static TMP_NONCE: AtomicU64 = AtomicU64::new(0);

/// Deterministic 32-byte cache key derived from shader bytes and compiler profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CacheKey([u8; 32]);

impl CacheKey {
    /// Computes a key from raw shader bytes, wave-mode tag, and compiler revision.
    #[must_use]
    pub fn compute(code: &[u8], profile_tag: &str, compiler_rev: &str) -> Self {
        let mut buf = Vec::with_capacity(code.len() + profile_tag.len() + compiler_rev.len() + 16);
        buf.extend_from_slice(&(profile_tag.len() as u64).to_le_bytes());
        buf.extend_from_slice(profile_tag.as_bytes());
        buf.extend_from_slice(&(compiler_rev.len() as u64).to_le_bytes());
        buf.extend_from_slice(compiler_rev.as_bytes());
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

    /// Looks up a cached, header-validated SPIR-V word stream by `key`.
    #[must_use]
    pub fn get(&self, key: CacheKey) -> Option<Vec<u32>> {
        let bytes = fs::read(self.entry_path(key)).ok()?;
        if !bytes.len().is_multiple_of(4) {
            return None;
        }
        let words: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&chunk| u32::from_le_bytes(chunk))
            .collect();
        if words.len() < SPIRV_MIN_WORDS || words[0] != SPIRV_MAGIC {
            return None;
        }
        Some(words)
    }

    /// Atomically stores `words` under `key`.
    ///
    /// # Errors
    /// Returns an I/O error if directories cannot be created or written.
    pub fn put(&self, key: CacheKey, words: &[u32]) -> io::Result<()> {
        let final_path = self.entry_path(key);
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        atomic_write(&final_path, &bytes)
    }

    fn entry_path(&self, key: CacheKey) -> PathBuf {
        let hex = key.hex();
        self.root.join(&hex[..2]).join(format!("{hex}.spv"))
    }
}

pub(crate) fn atomic_write(final_path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = final_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let nonce = TMP_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp_path = final_path.with_extension(format!("{}.{nonce}.tmp", std::process::id()));
    if let Err(err) = fs::write(&tmp_path, bytes) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp_path, final_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}
