//! Ray-traced indirect-light ambient floor/ceiling band and settle smoothing.

/// Bounds and settle duration for ray-traced indirect ambient lighting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmbientRtBand {
    /// Minimum indirect ambient level (prevents black indoor rooms).
    pub min_level: f32,
    /// Maximum indirect ambient level (prevents blown-out exposure swings).
    pub max_level: f32,
    /// Time in milliseconds for ambient adaptation to settle (`<= 0.0` snaps immediately).
    pub settle_ms: f32,
}

impl AmbientRtBand {
    /// Default RT ambient band (`[0.7, 1.5]`, `250 ms` settle).
    #[must_use]
    pub const fn default_rt_band() -> Self {
        Self {
            min_level: 0.7,
            max_level: 1.5,
            settle_ms: 250.0,
        }
    }

    /// Clamps a raw indirect lighting value into `[min_level, max_level]`.
    #[must_use]
    pub fn clamp_indirect(&self, raw: f32) -> f32 {
        raw.clamp(self.min_level, self.max_level)
    }

    /// Advances `current` toward clamped `target` over `dt_ms`.
    #[must_use]
    pub fn settle_step(&self, current: f32, target: f32, dt_ms: f32) -> f32 {
        let goal = self.clamp_indirect(target);
        if self.settle_ms <= 0.0 || dt_ms <= 0.0 {
            return if self.settle_ms <= 0.0 { goal } else { current };
        }
        let alpha = (dt_ms / self.settle_ms).clamp(0.0, 1.0);
        current + (goal - current) * alpha
    }
}
