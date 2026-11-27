//! Live RTX 4090 Laptop graphics render-pass TDD spec (`VS` + `PS` SPIR-V 1.6 -> RGBA8).

use cp_cache::SpirvCache;
use cp_config::RuntimeConfig;
use cp_gpu::GpuEngine;
use cp_spirv::graphics::{emit_fullscreen_triangle_vs, emit_solid_color_ps};
use cp_spirv::validate_vulkan13;
use std::env;

#[test]
fn renders_fullscreen_triangle_with_exact_rgba_pixels_on_gpu() -> Result<(), String> {
    let vs = emit_fullscreen_triangle_vs();
    let ps = emit_solid_color_ps([0.25, 0.5, 1.0, 1.0]);
    validate_vulkan13(&vs)?;
    validate_vulkan13(&ps)?;

    let cache = SpirvCache::new(env::temp_dir().join("cp-gpu-render-cache"));
    let engine = GpuEngine::new(RuntimeConfig::linux_nvidia_ada_30g(), cache)
        .map_err(|e| e.to_string())?;
    let pixels = engine
        .render_triangle(&vs, &ps, [64, 64])
        .map_err(|e| e.to_string())?;

    assert_eq!(pixels.len(), 64 * 64);
    // 0.25*255 ≈ 64, 0.5*255 ≈ 128, 1.0*255 = 255
    for (idx, px) in pixels.iter().enumerate() {
        assert!(
            px[0].abs_diff(64) <= 1
                && px[1].abs_diff(128) <= 1
                && px[2] == 255
                && px[3] == 255,
            "pixel {idx}: unexpected RGBA {px:?}"
        );
    }
    Ok(())
}
