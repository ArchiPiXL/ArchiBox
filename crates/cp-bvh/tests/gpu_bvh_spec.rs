//! Live RTX 4090 Laptop GPU TDD spec for 64-lane parallel ray-AABB traversal.

use cp_bvh::{Aabb, Ray, build_gpu_aabb64_ir, intersect_aabb};
use cp_ir::{emit_spirv, pair_wave64_for_wave32};
use cp_vk_sys::ComputeDevice;

#[test]
fn gpu_aabb64_kernel_matches_cpu_oracle_bit_exact() -> Result<(), String> {
    let ray = Ray {
        origin: [0.0, 0.0, -2.0],
        dir: [0.0, 0.0, 1.0],
        t_max: 100.0,
    };
    let mut boxes = Vec::with_capacity(64);
    for i in 0u8..64 {
        let z = f32::from(i) * 1.5;
        let x_off = if i % 3 == 0 { 10.0 } else { -1.0 }; // every 3rd box misses
        boxes.push(Aabb {
            min: [x_off, -1.0, z],
            max: [x_off + 2.0, 1.0, z + 1.0],
        });
    }

    let mut ssbo = vec![
        ray.origin[0].to_bits(),
        ray.origin[1].to_bits(),
        ray.origin[2].to_bits(),
        ray.t_max.to_bits(),
        (1.0_f32 / ray.dir[0]).to_bits(),
        (1.0_f32 / ray.dir[1]).to_bits(),
        (1.0_f32 / ray.dir[2]).to_bits(),
        0,
    ];
    for b in &boxes {
        for v in [b.min[0], b.min[1], b.min[2], b.max[0], b.max[1], b.max[2]] {
            ssbo.push(v.to_bits());
        }
    }
    ssbo.resize(392 + 64, 0);

    let paired = pair_wave64_for_wave32(&build_gpu_aabb64_ir());
    let spirv = emit_spirv(&paired);
    let dev = ComputeDevice::new().map_err(|e| e.to_string())?;
    let out = dev
        .dispatch_u32(&spirv, &ssbo, 1)
        .map_err(|e| e.to_string())?;

    for (idx, &aabb) in boxes.iter().enumerate() {
        let expected = intersect_aabb(ray, aabb).unwrap_or(-1.0_f32);
        let got = f32::from_bits(out[392 + idx]);
        assert_eq!(
            got.to_bits(),
            expected.to_bits(),
            "box {idx}: expected {expected}, got {got}"
        );
    }
    Ok(())
}
