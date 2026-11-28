//! Pure Xbox `xmem` 64 KiB page arena backed by `cp-mem::PageTracker`.

use core::ops::Range;
use cp_mem::{PAGE_SIZE, PageTracker};

/// Non-null base virtual address for Xbox guest allocations (256 MiB).
pub const XMEM_BASE_VA: u64 = 0x1000_0000;

/// Pure Xbox `xmem` 64 KiB page arena backed by `cp-mem`.
#[derive(Debug)]
pub struct XMemArena {
    total_bytes: u64,
    cursor: u64,
    tracker: PageTracker,
}

impl XMemArena {
    /// Creates an arena covering `total_bytes` starting at [`XMEM_BASE_VA`].
    #[must_use]
    pub fn new(total_bytes: u64) -> Self {
        Self {
            total_bytes,
            cursor: 0,
            tracker: PageTracker::new(total_bytes),
        }
    }

    /// Allocates a non-null 64 KiB-aligned guest virtual range of at least `size_bytes`.
    #[must_use]
    pub fn alloc(&mut self, size_bytes: u64) -> Option<Range<u64>> {
        let aligned = size_bytes.max(1).div_ceil(PAGE_SIZE).checked_mul(PAGE_SIZE)?;
        let end = self.cursor.checked_add(aligned)?;
        if end > self.total_bytes {
            return None;
        }
        let start_va = XMEM_BASE_VA.checked_add(self.cursor)?;
        let end_va = XMEM_BASE_VA.checked_add(end)?;
        self.cursor = end;
        Some(start_va..end_va)
    }

    /// Marks guest virtual `range` dirty for upload coalescing.
    pub fn mark_written(&mut self, range: Range<u64>) {
        let rel_start = range.start.saturating_sub(XMEM_BASE_VA);
        let rel_end = range.end.saturating_sub(XMEM_BASE_VA);
        self.tracker.mark_dirty(rel_start..rel_end);
    }

    /// Drains coalesced dirty 64 KiB guest virtual byte ranges.
    #[must_use]
    pub fn drain_uploads(&mut self) -> Vec<Range<u64>> {
        self.tracker
            .drain_dirty_runs()
            .into_iter()
            .map(|r| (XMEM_BASE_VA + r.start)..(XMEM_BASE_VA + r.end))
            .collect()
    }
}
