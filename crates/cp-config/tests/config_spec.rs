//! TDD specs for `cp-config` 4K upscaler preset matrix.

use cp_config::{DisplayProfile, UpscalerPreset};

#[test]
fn upscaler_presets_resolve_exact_4k_and_series_s_profiles() {
    assert_eq!(
        UpscalerPreset::Quality.to_display_profile(60),
        DisplayProfile {
            render_dims: [2560, 1440],
            output_dims: [3840, 2160],
            frame_interval_us: 16_666,
        }
    );
    assert_eq!(
        UpscalerPreset::Balanced.to_display_profile(30).render_dims,
        [2258, 1270]
    );
    assert_eq!(
        UpscalerPreset::Performance.to_display_profile(0),
        DisplayProfile {
            render_dims: [1920, 1080],
            output_dims: [3840, 2160],
            frame_interval_us: 33_333,
        }
    );
    assert_eq!(
        UpscalerPreset::Native4K.to_display_profile(60).render_dims,
        [3840, 2160]
    );
    assert_eq!(
        UpscalerPreset::SeriesS1080p.to_display_profile(30).output_dims,
        [1920, 1080]
    );
    assert_eq!(
        UpscalerPreset::Quality
            .to_display_profile(2_000_000)
            .frame_interval_us,
        1
    );
}
