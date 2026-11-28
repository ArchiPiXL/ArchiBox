//! Pure 64 KiB page-granular dirty tracking and rolling frame-time telemetry.

mod telemetry;
mod tracker;

pub use telemetry::FrameTimeStats;
pub use tracker::PageTracker;

/// Xbox Series physical page granule (64 KiB).
pub const PAGE_SIZE: u64 = 65_536;
