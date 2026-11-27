//! Pure Xbox `xmem` 64 KiB page arena backed by `cp-mem::PageTracker`.

use core::ops::Range;
use cp_mem::{PAGE_SIZE, PageTracker};

/// Pure Xbox `xmem` 64 KiB page arena backed by `cp-mem`.
#[derive(Debug)]
pub struct XMemArena {
    total_bytes: u64,
    cursor: u64,
    tracker: PageTracker,
}

impl XMemArena {
    /// Creates an arena covering `total_bytes`.
    #[must_use]
    pub fn new(total_bytes: u64) -> Self {
        Self {
            total_bytes,
            cursor: 0,
            tracker: PageTracker::new(total_bytes),
        }
    }

    /// Allocates a 64 KiB-aligned guest virtual range of at least `size_bytes`.
    #[must_use]
    pub fn alloc(&mut self, size_bytes: u64) -> Option<Range<u64>> {
        let aligned = size_bytes.max(1).div_ceil(PAGE_SIZE).checked_mul(PAGE_SIZE)?;
        let end = self.cursor.checked_add(aligned)?;
        if end > self.total_bytes {
            return None;
        }
        let range = self.cursor..end;
        self.cursor = end;
        Some(range)
    }

    /// Marks `range` dirty for upload coalescing.
    pub fn mark_written(&mut self, range: Range<u64>) {
        self.tracker.mark_dirty(range);
    }

    /// Drains coalesced dirty 64 KiB byte ranges.
    #[must_use]
    pub fn drain_uploads(&mut self) -> Vec<Range<u64>> {
        self.tracker.drain_dirty_runs()
    }
}
