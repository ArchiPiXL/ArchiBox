//! TDD specs for `cp-mem` (`PageTracker` and `FrameTimeStats`).

use cp_mem::{FrameTimeStats, PAGE_SIZE, PageTracker};

#[test]
fn page_tracker_coalesces_adjacent_dirty_pages_and_drains() {
    let mut empty = PageTracker::new(0);
    empty.mark_dirty(0..PAGE_SIZE);
    assert_eq!(empty.drain_dirty_runs(), Vec::new());

    let mut tracker = PageTracker::new(PAGE_SIZE * 16);
    // Inverted / empty range must be a no-op.
    tracker.mark_dirty(PAGE_SIZE..PAGE_SIZE);
    // Exact page-aligned range must dirty only page 1 (not page 2).
    tracker.mark_dirty(PAGE_SIZE..(PAGE_SIZE * 2));
    assert_eq!(tracker.drain_dirty_runs(), vec![PAGE_SIZE..(PAGE_SIZE * 2)]);

    // Adjacent pages coalesce; range extending past end clamps to page_count.
    tracker.mark_dirty(PAGE_SIZE..(PAGE_SIZE * 3 + 128));
    tracker.mark_dirty((PAGE_SIZE * 14)..(PAGE_SIZE * 20));
    assert_eq!(
        tracker.drain_dirty_runs(),
        vec![
            PAGE_SIZE..(PAGE_SIZE * 4),
            (PAGE_SIZE * 14)..(PAGE_SIZE * 16),
        ]
    );
    assert_eq!(tracker.drain_dirty_runs(), Vec::new());

    // Exact 64-page word boundary clamping catches off-by-one page indexing.
    let mut boundary = PageTracker::new(PAGE_SIZE * 64);
    boundary.mark_dirty((PAGE_SIZE * 63)..(PAGE_SIZE * 70));
    assert_eq!(
        boundary.drain_dirty_runs(),
        vec![(PAGE_SIZE * 63)..(PAGE_SIZE * 64)]
    );
}

#[test]
fn frame_time_stats_computes_percentiles_and_wraps_ring_buffer() {
    let mut stats = FrameTimeStats::new(100);
    assert!(stats.is_empty());
    assert_eq!(stats.percentiles(), None);

    stats.record(f32::NAN);
    stats.record(f32::INFINITY);
    assert!(stats.is_empty());

    for i in 1_u16..=100 {
        stats.record(f32::from(i));
    }
    assert!(!stats.is_empty());
    assert_eq!(stats.len(), 100);
    assert_eq!(stats.percentiles(), Some((50.0, 95.0, 99.0)));

    // Ring buffer wrap-around overwrites oldest samples in FIFO order.
    let mut ring = FrameTimeStats::new(4);
    for v in [10.0_f32, 20.0, 30.0, 40.0, 1.0, 2.0, 3.0, 4.0, 5.0] {
        ring.record(v);
    }
    assert_eq!(ring.len(), 4);
    assert_eq!(ring.percentiles(), Some((3.0, 4.0, 4.0)));
}
