//! VRAM budget snapshot and rolling frame-time percentile telemetry.

/// Point-in-time GPU memory telemetry comparing usage, OS budget, and hardware capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VramSnapshot {
    /// Bytes currently allocated by this process in device-local memory.
    pub local_usage_bytes: u64,
    /// Dynamic OS/driver budget (e.g. `VK_EXT_memory_budget`).
    pub os_budget_bytes: u64,
    /// Total physical dedicated VRAM capacity of the GPU.
    pub dedicated_capacity_bytes: u64,
}

impl VramSnapshot {
    /// Remaining headroom before exceeding the OS budget.
    #[must_use]
    pub const fn headroom_bytes(&self) -> u64 {
        self.os_budget_bytes.saturating_sub(self.local_usage_bytes)
    }

    /// Returns `true` when current usage exceeds the dynamic OS budget.
    #[must_use]
    pub const fn over_budget(&self) -> bool {
        self.local_usage_bytes > self.os_budget_bytes
    }

    /// Integer percentage (`0..=100+`) of dedicated VRAM currently used.
    #[must_use]
    pub const fn usage_percent(&self) -> u64 {
        match self.dedicated_capacity_bytes {
            0 => 0,
            cap => self.local_usage_bytes.saturating_mul(100) / cap,
        }
    }
}

/// Fixed-capacity ring buffer computing `p50`, `p95`, and `p99` frame times in ms.
#[derive(Debug, Clone)]
pub struct FrameTimeStats {
    samples: Vec<f32>,
    capacity: usize,
    cursor: usize,
}

impl FrameTimeStats {
    /// Creates a rolling stats tracker retaining up to `capacity` samples (min 1).
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            samples: Vec::with_capacity(cap),
            capacity: cap,
            cursor: 0,
        }
    }

    /// Records a single frame duration in milliseconds.
    pub fn record(&mut self, ms: f32) {
        if self.samples.len() < self.capacity {
            self.samples.push(ms);
        } else {
            self.samples[self.cursor] = ms;
            self.cursor = (self.cursor + 1) % self.capacity;
        }
    }

    /// Number of recorded samples currently in the rolling window.
    #[must_use]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Returns `true` when no frame times have been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Computes `(p50, p95, p99)` nearest-rank percentiles in milliseconds.
    #[must_use]
    pub fn percentiles(&self) -> Option<(f32, f32, f32)> {
        if self.samples.is_empty() {
            return None;
        }
        let mut sorted = self.samples.clone();
        sorted.sort_by(f32::total_cmp);
        let last = sorted.len() - 1;
        Some((
            sorted[(last * 50) / 100],
            sorted[(last * 95) / 100],
            sorted[(last * 99) / 100],
        ))
    }
}
