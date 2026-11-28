//! Declarative, byte-verified binary patch registry ("porting, not emulating").

use core::fmt;

/// Single version-checked binary patch applied to a guest image slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BytePatch {
    /// Stable identifier (e.g., `"port-descriptors"`).
    pub id: &'static str,
    /// Byte offset inside the target image.
    pub offset: usize,
    /// Exact bytes that must be present before patching.
    pub expected: &'static [u8],
    /// Replacement bytes (must match `expected.len()`).
    pub replacement: &'static [u8],
}

/// Failure returned when verifying or applying a [`BytePatch`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchError {
    /// `expected` and `replacement` lengths differed.
    LengthMismatch(&'static str),
    /// Patch range fell outside the target buffer.
    OutOfBounds(&'static str),
    /// Existing bytes did not match `expected` (wrong game build).
    ExpectedBytesMismatch(&'static str),
    /// Two registered patches target overlapping byte ranges.
    OverlappingRange(&'static str),
}

impl fmt::Display for PatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LengthMismatch(id) => write!(f, "patch `{id}` length mismatch"),
            Self::OutOfBounds(id) => write!(f, "patch `{id}` out of bounds"),
            Self::ExpectedBytesMismatch(id) => write!(f, "patch `{id}` expected bytes mismatch"),
            Self::OverlappingRange(id) => write!(f, "patch `{id}` overlaps another patch"),
        }
    }
}

impl std::error::Error for PatchError {}

/// Ordered registry of declarative [`BytePatch`] entries.
#[derive(Debug, Default, Clone)]
pub struct PatchRegistry {
    patches: Vec<BytePatch>,
}

impl PatchRegistry {
    /// Creates an empty patch registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            patches: Vec::new(),
        }
    }

    /// Registers a new byte-verified patch.
    pub fn register(&mut self, patch: BytePatch) {
        self.patches.push(patch);
    }

    /// Atomically verifies every registered patch against `image` before writing.
    ///
    /// # Errors
    /// Returns [`PatchError`] without modifying `image` if any check fails.
    pub fn apply_all(&self, image: &mut [u8]) -> Result<usize, PatchError> {
        let mut ranges: Vec<(usize, usize, &'static str)> = Vec::with_capacity(self.patches.len());
        for patch in &self.patches {
            verify_patch(patch, image)?;
            let end = patch.offset + patch.replacement.len();
            if ranges.iter().any(|&(s, e, _)| patch.offset < e && s < end) {
                return Err(PatchError::OverlappingRange(patch.id));
            }
            ranges.push((patch.offset, end, patch.id));
        }
        for patch in &self.patches {
            let end = patch.offset + patch.replacement.len();
            image[patch.offset..end].copy_from_slice(patch.replacement);
        }
        Ok(self.patches.len())
    }
}

fn verify_patch(patch: &BytePatch, image: &[u8]) -> Result<(), PatchError> {
    if patch.expected.len() != patch.replacement.len() {
        return Err(PatchError::LengthMismatch(patch.id));
    }
    let end = patch
        .offset
        .checked_add(patch.expected.len())
        .ok_or(PatchError::OutOfBounds(patch.id))?;
    let current = image
        .get(patch.offset..end)
        .ok_or(PatchError::OutOfBounds(patch.id))?;
    if current != patch.expected {
        return Err(PatchError::ExpectedBytesMismatch(patch.id));
    }
    Ok(())
}
