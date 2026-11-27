//! Fingerprinted negative cache (`BadCache`) for known-failing shader keys.
//!
//! Automatically invalidates when the compiler or driver fingerprint changes so
//! newly fixed shaders are always retried on the next run.

use crate::CacheKey;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::PathBuf;

const FP_PREFIX: &str = "fp:";

/// Persistent set of shader keys that previously failed compilation or validation.
#[derive(Debug, Clone)]
pub struct BadCache {
    path: PathBuf,
    fingerprint: String,
    entries: BTreeSet<String>,
}

impl BadCache {
    /// Loads a negative cache from `path`, discarding entries if `fingerprint` differs.
    #[must_use]
    pub fn load(path: PathBuf, fingerprint: impl Into<String>) -> Self {
        let fingerprint = fingerprint.into();
        let mut entries = BTreeSet::new();
        if let Ok(text) = fs::read_to_string(&path) {
            let mut lines = text.lines();
            let header = lines.next().unwrap_or_default().trim();
            if header.strip_prefix(FP_PREFIX) == Some(fingerprint.as_str()) {
                for line in lines.map(str::trim).filter(|l| !l.is_empty()) {
                    entries.insert(line.to_owned());
                }
            }
        }
        Self {
            path,
            fingerprint,
            entries,
        }
    }

    /// Records `key` as a known-bad shader under the active fingerprint.
    pub fn mark_bad(&mut self, key: CacheKey) {
        self.entries.insert(key.hex());
    }

    /// Returns `true` if `key` is blacklisted under the active fingerprint.
    #[must_use]
    pub fn is_bad(&self, key: CacheKey) -> bool {
        self.entries.contains(&key.hex())
    }

    /// Number of blacklisted entries currently tracked.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no entries are blacklisted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Atomically persists the blacklist via `.tmp` -> rename.
    ///
    /// # Errors
    /// Returns an I/O error if parent directories or the file cannot be written.
    pub fn save(&self) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = format!("{FP_PREFIX}{}\n", self.fingerprint);
        for key in &self.entries {
            out.push_str(key);
            out.push('\n');
        }
        let tmp_path = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp_path, out)?;
        fs::rename(&tmp_path, &self.path)
    }
}
