//! TDD specs for `cp-mem` (64 KiB dirty-page coalescing + LRU budget eviction).

use cp_mem::{BudgetPool, PAGE_SIZE, PageTracker};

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
