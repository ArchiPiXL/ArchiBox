//! TDD specs for `cp-config` upscaler presets and display profiles.

use cp_config::{DisplayProfile, UpscalerPreset};

#[test]
fn upscaler_presets_resolve_exact_4k_and_series_s_profiles() {
    let q: DisplayProfile = UpscalerPreset::Quality.to_display_profile(60);
    assert_eq!(q.render_dims, [2560, 1440]);
    assert_eq!(q.output_dims, [3840, 2160]);
    assert_eq!(q.frame_interval_us, 16_666);

    let b = UpscalerPreset::Balanced.to_display_profile(60);
    assert_eq!(b.render_dims, [2258, 1270]);
    assert_eq!(b.output_dims, [3840, 2160]);

    let p = UpscalerPreset::Performance.to_display_profile(120);
    assert_eq!(p.render_dims, [1920, 1080]);
    assert_eq!(p.frame_interval_us, 8_333);

    let native = UpscalerPreset::Native4K.to_display_profile(0);
    assert_eq!(native.render_dims, [3840, 2160]);
    assert_eq!(native.frame_interval_us, 33_333);

    let ss = UpscalerPreset::SeriesS1080p.to_display_profile(30);
    assert_eq!(ss.render_dims, [1920, 1080]);
    assert_eq!(ss.output_dims, [1920, 1080]);
}
