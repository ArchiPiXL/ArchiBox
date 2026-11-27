//! 64-sharded dirty-page journal with bounded per-sync fault draining.
//!
//! Splits dirty-page tracking across 64 independent partitions (`page % 64`)
//! so submission and fault threads avoid single-lock contention, while a
//! per-sync page cap prevents frame-time spikes on heavy streaming frames.

use crate::PAGE_SIZE;
use std::collections::BTreeSet;
use std::ops::Range;

/// Number of independent dirty-page journal shards.
pub const JOURNAL_SHARDS: usize = 64;

/// 64-way sharded dirty-page journal with bounded draining.
#[derive(Debug, Clone)]
pub struct ShardedJournal {
    shards: Vec<BTreeSet<u64>>,
}

impl Default for ShardedJournal {
    fn default() -> Self {
        Self::new()
    }
}

impl ShardedJournal {
    /// Creates an empty 64-shard dirty-page journal.
    #[must_use]
    pub fn new() -> Self {
        Self {
            shards: vec![BTreeSet::new(); JOURNAL_SHARDS],
        }
    }

    /// Records a single 64 KiB page index into its deterministic shard.
    pub fn record_page(&mut self, page_idx: u64) {
        let shard = usize::try_from(page_idx % (JOURNAL_SHARDS as u64)).unwrap_or(0);
        self.shards[shard].insert(page_idx);
    }

    /// Records every 64 KiB page overlapped by `byte_range`.
    pub fn record_range(&mut self, byte_range: Range<u64>) {
        if byte_range.start >= byte_range.end {
            return;
        }
        let first = byte_range.start / PAGE_SIZE;
        let last = (byte_range.end - 1) / PAGE_SIZE;
        for page in first..=last {
            self.record_page(page);
        }
    }

    /// Total number of pending dirty pages across all 64 shards.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.shards.iter().map(BTreeSet::len).sum()
    }

    /// Drains up to `max_pages` sorted page indices from a single `shard`.
    #[must_use]
    pub fn drain_shard(&mut self, shard: usize, max_pages: usize) -> Vec<u64> {
        let Some(set) = self.shards.get_mut(shard) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(max_pages.min(set.len()));
        while out.len() < max_pages {
            let Some(page) = set.pop_first() else {
                break;
            };
            out.push(page);
        }
        out
    }

    /// Drains up to `max_pages` dirty pages across all shards (bounded fault cap).
    #[must_use]
    pub fn drain_all_bounded(&mut self, max_pages: usize) -> Vec<u64> {
        let mut out = Vec::with_capacity(max_pages.min(self.pending_count()));
        for shard in 0..JOURNAL_SHARDS {
            let rem = max_pages.saturating_sub(out.len());
            if rem == 0 {
                break;
            }
            out.extend(self.drain_shard(shard, rem));
        }
        out
    }
}
