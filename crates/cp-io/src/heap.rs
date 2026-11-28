//! Real OS-backed virtual memory heap (`mmap` / `munmap`) for Xbox `XMem*` and Win32 allocations.

use crate::IoToken;
use crate::exec::{ANON_FD, MAP_FAILED, MAP_PRIV_ANON, PROT_RW, mmap, munmap};
use core::ffi::c_void;
use std::collections::BTreeMap;

const ALIGN_64K: usize = 65_536;

/// Tracks live 64 KiB-aligned anonymous OS `mmap` regions allocated for guest code.
#[derive(Debug, Default)]
pub struct VirtualHeap {
    regions: BTreeMap<u64, usize>,
    total_bytes: usize,
}

impl VirtualHeap {
    /// Creates an empty OS-backed virtual heap.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            regions: BTreeMap::new(),
            total_bytes: 0,
        }
    }

    /// Allocates at least `size` bytes of zeroed RW OS memory (rounded up to 64 KiB)
    /// and returns its real virtual address, or `None` on invalid size / `mmap` failure.
    pub fn alloc(&mut self, _io: &IoToken, size: u64) -> Option<u64> {
        let req = usize::try_from(size).ok()?;
        if req == 0 {
            return None;
        }
        let mapped_len = req.checked_add(ALIGN_64K - 1)? / ALIGN_64K * ALIGN_64K;
        // SAFETY: Anonymous private RW mapping of 64 KiB-aligned `mapped_len` bytes.
        let raw = unsafe {
            mmap(
                core::ptr::null_mut(),
                mapped_len,
                PROT_RW,
                MAP_PRIV_ANON,
                ANON_FD,
                0,
            )
        };
        if raw == MAP_FAILED {
            return None;
        }
        let va = raw as usize as u64;
        self.regions.insert(va, mapped_len);
        self.total_bytes = self.total_bytes.saturating_add(mapped_len);
        Some(va)
    }

    /// Frees a previously allocated region at `va`, returning `true` if it was live.
    pub fn free(&mut self, _io: &IoToken, va: u64) -> bool {
        let Some(mapped_len) = self.regions.remove(&va) else {
            return false;
        };
        self.total_bytes = self.total_bytes.saturating_sub(mapped_len);
        if let Ok(addr) = usize::try_from(va) {
            // SAFETY: `addr` and `mapped_len` come from a live `mmap` entry in `self.regions`.
            let _ = unsafe { munmap(addr as *mut c_void, mapped_len) };
        }
        true
    }

    /// Returns the number of currently live allocations.
    #[must_use]
    pub fn live_allocations(&self) -> usize {
        self.regions.len()
    }

    /// Returns the total OS-mapped bytes currently live in this heap.
    #[must_use]
    pub const fn live_bytes(&self) -> usize {
        self.total_bytes
    }
}

impl Drop for VirtualHeap {
    fn drop(&mut self) {
        let entries: Vec<(u64, usize)> = self.regions.iter().map(|(&k, &v)| (k, v)).collect();
        self.regions.clear();
        self.total_bytes = 0;
        for (va, mapped_len) in entries {
            if let Ok(addr) = usize::try_from(va) {
                // SAFETY: Every entry in `self.regions` is a live `mmap` owned by `self`.
                let _ = unsafe { munmap(addr as *mut c_void, mapped_len) };
            }
        }
    }
}
