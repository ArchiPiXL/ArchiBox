//! 4K upscaler preset matrix and frame-pacing interval configuration.

/// Temporal upscaling preset (FSR / DLSS) mapping render resolution to output resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpscalerPreset {
    /// 2560x1440 render -> 3840x2160 output (4K Quality).
    Quality,
    /// 2258x1270 render -> 3840x2160 output (4K Balanced).
    Balanced,
    /// 1920x1080 render -> 3840x2160 output (4K Performance).
    Performance,
    /// 3840x2160 native 4K render and output.
    Native4K,
    /// 1920x1080 console Series S profile.
    SeriesS1080p,
}

/// Resolved render/output dimensions and frame-pacing interval in microseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayProfile {
    /// Internal rendering resolution `[width, height]`.
    pub render_dims: [u32; 2],
    /// Final presentation resolution `[width, height]`.
    pub output_dims: [u32; 2],
    /// Target frame interval in microseconds (e.g. `16_666` for 60 FPS, `33_333` for 30 FPS).
    pub frame_interval_us: u32,
}

impl UpscalerPreset {
    /// Resolves this preset and `target_fps` into an exact [`DisplayProfile`].
    #[must_use]
    pub const fn to_display_profile(self, target_fps: u32) -> DisplayProfile {
        let (render_dims, output_dims) = match self {
            Self::Quality => ([2560, 1440], [3840, 2160]),
            Self::Balanced => ([2258, 1270], [3840, 2160]),
            Self::Performance => ([1920, 1080], [3840, 2160]),
            Self::Native4K => ([3840, 2160], [3840, 2160]),
            Self::SeriesS1080p => ([1920, 1080], [1920, 1080]),
        };
        let fps = if target_fps == 0 { 30 } else { target_fps };
        let interval = 1_000_000 / fps;
        DisplayProfile {
            render_dims,
            output_dims,
            frame_interval_us: if interval == 0 { 1 } else { interval },
        }
    }
}
