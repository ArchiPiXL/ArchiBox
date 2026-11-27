//! TDD specs for `cp-mem` (64 KiB dirty-page coalescing + LRU budget eviction).

use cp_mem::{
    BudgetPool, FrameTimeStats, JOURNAL_SHARDS, PAGE_SIZE, PageTracker, ShardedJournal,
    VramSnapshot,
};

#[test]
fn coalesces_adjacent_dirty_pages_and_clears_on_drain() {
    let mut tracker = PageTracker::new(PAGE_SIZE * 10);
    tracker.mark_dirty(100..PAGE_SIZE + 50); // pages 0, 1
    tracker.mark_dirty(PAGE_SIZE * 2..PAGE_SIZE * 2 + 16); // page 2 (adjacent!)
    tracker.mark_dirty(PAGE_SIZE * 5..PAGE_SIZE * 6); // page 5

    let runs = tracker.drain_dirty_runs();
    assert_eq!(runs, vec![0..PAGE_SIZE * 3, PAGE_SIZE * 5..PAGE_SIZE * 6]);
    assert_eq!(tracker.drain_dirty_runs(), Vec::new());
}

#[test]
fn evicts_least_recently_used_entries_to_stay_within_budget() {
    let mut pool = BudgetPool::new(100);
    assert_eq!(pool.touch(1, 40), Vec::<u64>::new());
    assert_eq!(pool.touch(2, 40), Vec::<u64>::new());
    assert_eq!(pool.used_bytes(), 80);

    // Refresh 1 so 2 becomes least-recently-used.
    assert_eq!(pool.touch(1, 40), Vec::<u64>::new());
    let evicted = pool.touch(3, 50);
    assert_eq!(evicted, vec![2]);
    assert_eq!(pool.used_bytes(), 90);
}

#[test]
fn vram_snapshot_tracks_headroom_and_budget_pressure() {
    let ok = VramSnapshot {
        local_usage_bytes: 8_000,
        os_budget_bytes: 12_000,
        dedicated_capacity_bytes: 16_000,
    };
    assert_eq!(ok.headroom_bytes(), 4_000);
    assert!(!ok.over_budget());
    assert_eq!(ok.usage_percent(), 50);

    let over = VramSnapshot {
        local_usage_bytes: 14_000,
        os_budget_bytes: 12_000,
        dedicated_capacity_bytes: 16_000,
    };
    assert_eq!(over.headroom_bytes(), 0);
    assert!(over.over_budget());
    assert_eq!(over.usage_percent(), 87);
}

#[test]
fn frame_time_stats_computes_p50_p95_p99_with_ring_eviction() {
    let mut stats = FrameTimeStats::new(100);
    assert!(stats.is_empty());
    assert_eq!(stats.percentiles(), None);

    // Push 101 samples (0.0..=100.0): 0.0 gets evicted by 100.0 -> 1.0..=100.0
    for i in 0..=100_u16 {
        stats.record(f32::from(i));
    }
    assert_eq!(stats.len(), 100);
    let pct = stats.percentiles();
    assert!(pct.is_some());
    let (p50, p95, p99) = pct.unwrap_or((0.0, 0.0, 0.0));
    assert!((p50 - 50.0).abs() < 1.5);
    assert!((p95 - 95.0).abs() < 1.5);
    assert!((p99 - 99.0).abs() < 1.5);
    assert!(p50 <= p95 && p95 <= p99);
}

#[test]
fn sharded_journal_routes_pages_and_enforces_bounded_drain() {
    assert_eq!(JOURNAL_SHARDS, 64);
    let mut journal = ShardedJournal::new();
    // Pages 0, 64, 128 all hash to shard 0; pages 1..=20 span shards 1..=20.
    journal.record_page(0);
    journal.record_page(64);
    journal.record_page(128);
    journal.record_range(PAGE_SIZE..PAGE_SIZE * 21);
    assert_eq!(journal.pending_count(), 23);

    // Bounded single-shard drain leaves remaining pages intact.
    assert_eq!(journal.drain_shard(0, 2), vec![0, 64]);
    assert_eq!(journal.pending_count(), 21);

    // Bounded global drain respects the 16-page cap.
    let batch = journal.drain_all_bounded(16);
    assert_eq!(batch.len(), 16);
    assert_eq!(journal.pending_count(), 5);

    let rest = journal.drain_all_bounded(16);
    assert_eq!(rest.len(), 5);
    assert_eq!(journal.pending_count(), 0);
}
