//! Compact 64 KiB page dirty bitset with contiguous run coalescing.

use crate::PAGE_SIZE;
use core::ops::Range;

/// Compact bitset tracking dirty 64 KiB pages and coalescing upload runs.
#[derive(Debug, Clone)]
pub struct PageTracker {
    words: Vec<u64>,
    page_count: usize,
}

impl PageTracker {
    /// Creates a clean tracker covering `total_bytes` (rounded up to 64 KiB pages).
    #[must_use]
    pub fn new(total_bytes: u64) -> Self {
        let page_count = usize::try_from(total_bytes.div_ceil(PAGE_SIZE)).unwrap_or(0);
        Self {
            words: vec![0; page_count.div_ceil(64)],
            page_count,
        }
    }

    /// Marks every 64 KiB page overlapping `byte_range` as dirty.
    pub fn mark_dirty(&mut self, byte_range: Range<u64>) {
        if byte_range.start >= byte_range.end || self.page_count == 0 {
            return;
        }
        let last_page = self.page_count - 1;
        let first = usize::try_from(byte_range.start / PAGE_SIZE).unwrap_or(self.page_count);
        let last = usize::try_from((byte_range.end - 1) / PAGE_SIZE)
            .map_or(last_page, |p| p.min(last_page));
        for page in first..=last {
            self.words[page / 64] |= 1u64 << (page % 64);
        }
    }

    /// Drains all dirty pages as coalesced, ascending byte ranges.
    #[must_use]
    pub fn drain_dirty_runs(&mut self) -> Vec<Range<u64>> {
        let mut runs = Vec::new();
        let mut run_start: Option<usize> = None;
        for page in 0..self.page_count {
            let dirty = (self.words[page / 64] & (1u64 << (page % 64))) != 0;
            if dirty && run_start.is_none() {
                run_start = Some(page);
            } else if !dirty && let Some(start) = run_start.take() {
                runs.push((start as u64 * PAGE_SIZE)..(page as u64 * PAGE_SIZE));
            }
        }
        if let Some(start) = run_start {
            runs.push((start as u64 * PAGE_SIZE)..(self.page_count as u64 * PAGE_SIZE));
        }
        self.words.fill(0);
        runs
    }
}
