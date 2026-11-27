//! TDD specs for Xbox 256B micro-tile detiling (CPU reference + live RTX 4090M GPU).

use cp_formats::{
    SurfaceDims, build_gpu_detile_microtile_ir, detile_256b_u32, swizzle_256b_index, tile_256b_u32,
};
use cp_ir::{emit_spirv, pair_wave64_for_wave32};
use cp_vk_sys::ComputeDevice;

#[test]
fn morton_swizzle_maps_8x8_microtile_bijectively() {
    let dims = SurfaceDims {
        width: 8,
        height: 8,
    };
    let mut seen = [false; 64];
    for y in 0..8 {
        for x in 0..8 {
            let idx = swizzle_256b_index(dims, x, y);
            assert!(idx < 64);
            assert!(!seen[idx], "duplicate tiled index {idx} at ({x}, {y})");
            seen[idx] = true;
        }
    }
    assert_eq!(swizzle_256b_index(dims, 1, 0), 1);
    assert_eq!(swizzle_256b_index(dims, 0, 1), 2);
    assert_eq!(swizzle_256b_index(dims, 1, 1), 3);
}

#[test]
fn cpu_tile_and_detile_roundtrips_16x16_surface() {
    let dims = SurfaceDims {
        width: 16,
        height: 16,
    };
    let linear: Vec<u32> = (0u32..256).map(|i| 0xA000_0000 | i).collect();
    let tiled = tile_256b_u32(&linear, dims);
    assert_eq!(tiled.len(), linear.len());
    assert_ne!(tiled, linear);
    let detiled = detile_256b_u32(&tiled, dims);
    assert_eq!(detiled, linear);
}

#[test]
fn gpu_compute_detiler_matches_cpu_reference_bit_exact() -> Result<(), String> {
    let dims = SurfaceDims {
        width: 8,
        height: 8,
    };
    let linear: Vec<u32> = (0u32..64).map(|i| 0xCAFE_0000 | i).collect();
    let tiled = tile_256b_u32(&linear, dims);
    let expected = detile_256b_u32(&tiled, dims);

    let ir = pair_wave64_for_wave32(&build_gpu_detile_microtile_ir());
    let spirv = emit_spirv(&ir);

    // SSBO layout: [0..64] = tiled input, [64..128] = linear output
    let mut ssbo = tiled;
    ssbo.resize(128, 0);

    let dev = ComputeDevice::new().map_err(|e| e.to_string())?;
    let out = dev
        .dispatch_u32(&spirv, &ssbo, 1)
        .map_err(|e| e.to_string())?;
    assert_eq!(&out[64..128], expected.as_slice());
    Ok(())
}
