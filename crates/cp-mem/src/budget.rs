//! Deterministic LRU eviction pool enforcing a strict RAM/VRAM byte cap.

use std::collections::BTreeMap;

/// Deterministic LRU eviction pool enforcing a strict byte ceiling.
#[derive(Debug, Default)]
pub struct BudgetPool {
    cap_bytes: u64,
    used_bytes: u64,
    tick: u64,
    entries: BTreeMap<u64, (u64, u64)>,
}

impl BudgetPool {
    /// Creates a budget pool that never retains more than `cap_bytes`.
    #[must_use]
    pub const fn new(cap_bytes: u64) -> Self {
        Self {
            cap_bytes,
            used_bytes: 0,
            tick: 0,
            entries: BTreeMap::new(),
        }
    }

    /// Registers or refreshes `id` of `size_bytes`, returning evicted IDs in LRU order.
    #[must_use]
    pub fn touch(&mut self, id: u64, size_bytes: u64) -> Vec<u64> {
        self.tick += 1;
        if let Some((old_size, _)) = self.entries.insert(id, (size_bytes, self.tick)) {
            self.used_bytes = self.used_bytes.saturating_sub(old_size);
        }
        self.used_bytes = self.used_bytes.saturating_add(size_bytes);
        self.evict_excess(id)
    }

    /// Returns total currently resident bytes.
    #[must_use]
    pub const fn used_bytes(&self) -> u64 {
        self.used_bytes
    }

    fn evict_excess(&mut self, protected: u64) -> Vec<u64> {
        let mut evicted = Vec::new();
        while self.used_bytes > self.cap_bytes {
            let Some((&victim, &(size, _))) = self
                .entries
                .iter()
                .filter(|&(&id, _)| id != protected)
                .min_by_key(|&(_, &(_, ts))| ts)
            else {
                break;
            };
            self.entries.remove(&victim);
            self.used_bytes = self.used_bytes.saturating_sub(size);
            evicted.push(victim);
        }
        evicted
    }
}
