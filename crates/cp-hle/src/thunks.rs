//! Deterministic O(1) virtual thunk table mapping IAT addresses to HLE imports.

use crate::HleLibrary;

/// Base virtual address for synthetic `ArchiBox` HLE IAT thunks.
pub const THUNK_BASE_VA: u64 = 0xFFFF_8000_0000_0000;
const THUNK_STRIDE: u64 = 16;

/// Single bound HLE thunk entry linking a virtual IAT address to `(HleLibrary, symbol)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThunkEntry {
    /// Virtual address written into the mapped PE64 Import Address Table.
    pub va: u64,
    /// Target HLE module.
    pub lib: HleLibrary,
    /// Imported symbol name.
    pub symbol: String,
}

/// Deterministic, zero-`unsafe` registry of bound HLE IAT thunks.
#[derive(Debug, Default, Clone)]
pub struct ThunkTable {
    entries: Vec<ThunkEntry>,
}

impl ThunkTable {
    /// Creates an empty HLE thunk table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Binds `(dll, symbol)` if `dll` belongs to an HLE module, returning its
    /// deterministic virtual thunk address (or `0` for non-HLE DLLs).
    pub fn bind(&mut self, dll: &str, symbol: &str) -> u64 {
        let Some(lib) = HleLibrary::from_dll_name(dll) else {
            return 0;
        };
        let idx = u64::try_from(self.entries.len()).unwrap_or(0);
        let va = THUNK_BASE_VA + idx * THUNK_STRIDE;
        self.entries.push(ThunkEntry {
            va,
            lib,
            symbol: symbol.to_owned(),
        });
        va
    }

    /// Looks up a bound HLE thunk entry by its virtual address in O(1) time.
    #[must_use]
    pub fn lookup(&self, va: u64) -> Option<&ThunkEntry> {
        let offset = va.checked_sub(THUNK_BASE_VA)?;
        if !offset.is_multiple_of(THUNK_STRIDE) {
            return None;
        }
        let idx = usize::try_from(offset / THUNK_STRIDE).ok()?;
        self.entries.get(idx)
    }

    /// Returns all bound HLE thunk entries in binding order.
    #[must_use]
    pub fn entries(&self) -> &[ThunkEntry] {
        &self.entries
    }
}
