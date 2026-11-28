//! Rolling frame-time percentile telemetry.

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

    /// Records a single finite frame duration in milliseconds (non-finite values are ignored).
    pub fn record(&mut self, ms: f32) {
        if !ms.is_finite() {
            return;
        }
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
