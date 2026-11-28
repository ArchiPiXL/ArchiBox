//! Offline `xgameruntime.dll` / `libHttpClient.GDK.dll` user profile & persistent `XGameSave` VFS (`GDK-01`).

use crate::vfs::VirtualFs;
use std::fs;
use std::path::PathBuf;

/// Offline Xbox Live user identity returned to `xgameruntime.dll` (`XUser*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XUserProfile {
    /// 64-bit Xbox User ID (`XUID`).
    pub xuid: u64,
    /// Display gamertag.
    pub gamertag: String,
    /// BCP-47 locale tag (e.g. `"en-US"`).
    pub locale: String,
}

impl XUserProfile {
    /// Returns the default offline local player profile.
    #[must_use]
    pub fn offline_default() -> Self {
        Self {
            xuid: 0x0009_0000_0000_0001,
            gamertag: String::from("ArchiPlayer"),
            locale: String::from("en-US"),
        }
    }
}

/// Persistent offline `XGameSave` container/blob store backed by Linux `U:\saves\`.
#[derive(Debug, Clone)]
pub struct XGameSaveStore {
    vfs: VirtualFs,
    profile: XUserProfile,
}

impl XGameSaveStore {
    /// Creates a save-game store rooted inside `vfs`'s `U:` user drive for `profile`.
    #[must_use]
    pub const fn new(vfs: VirtualFs, profile: XUserProfile) -> Self {
        Self { vfs, profile }
    }

    /// Returns the active offline [`XUserProfile`].
    #[must_use]
    pub const fn profile(&self) -> &XUserProfile {
        &self.profile
    }

    fn blob_path(&self, container: &str, blob: &str) -> Result<PathBuf, String> {
        if container.is_empty()
            || blob.is_empty()
            || container.contains(['/', '\\'])
            || blob.contains(['/', '\\'])
        {
            return Err(String::from("invalid XGameSave container or blob name"));
        }
        let guest = format!(r"U:\saves\{container}\{blob}");
        self.vfs
            .resolve(&guest)
            .ok_or_else(|| format!("rejected unsafe XGameSave path: {guest}"))
    }

    /// Writes `data` atomically into save container `container` under blob name `blob`.
    ///
    /// # Errors
    /// Returns an error string if the name is invalid or filesystem write fails.
    pub fn write_blob(&self, container: &str, blob: &str, data: &[u8]) -> Result<(), String> {
        let path = self.blob_path(container, blob)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
        }
        fs::write(&path, data).map_err(|e| format!("write blob failed: {e}"))
    }

    /// Reads the raw bytes of `blob` from `container`.
    ///
    /// # Errors
    /// Returns an error string if the blob does not exist or cannot be read.
    pub fn read_blob(&self, container: &str, blob: &str) -> Result<Vec<u8>, String> {
        let path = self.blob_path(container, blob)?;
        fs::read(&path).map_err(|e| format!("read blob failed: {e}"))
    }

    /// Deletes `blob` from `container`, returning `true` if it existed.
    ///
    /// # Errors
    /// Returns an error string if the name is invalid or removal fails unexpectedly.
    pub fn delete_blob(&self, container: &str, blob: &str) -> Result<bool, String> {
        let path = self.blob_path(container, blob)?;
        if !path.exists() {
            return Ok(false);
        }
        fs::remove_file(&path).map_err(|e| format!("delete blob failed: {e}"))?;
        Ok(true)
    }

    /// Lists all blob filenames currently stored in `container` (sorted).
    ///
    /// # Errors
    /// Returns an error string if the container name is invalid.
    pub fn list_blobs(&self, container: &str) -> Result<Vec<String>, String> {
        if container.is_empty() || container.contains(['/', '\\']) {
            return Err(String::from("invalid XGameSave container name"));
        }
        let dir = self
            .vfs
            .resolve(&format!(r"U:\saves\{container}"))
            .ok_or_else(|| String::from("unsafe container path"))?;
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| format!("read_dir failed: {e}"))? {
            if let Ok(ent) = entry
                && let Some(name) = ent.file_name().to_str()
            {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }
}
