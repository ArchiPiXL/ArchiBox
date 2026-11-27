//! Pure 64 KiB page-granular dirty tracking and LRU RAM/VRAM budget enforcer.

mod budget;
mod journal;
mod telemetry;
mod tracker;

pub use budget::BudgetPool;
pub use journal::{JOURNAL_SHARDS, ShardedJournal};
pub use telemetry::{FrameTimeStats, VramSnapshot};
pub use tracker::PageTracker;

/// Xbox Series physical page granule (64 KiB).
pub const PAGE_SIZE: u64 = 65_536;
