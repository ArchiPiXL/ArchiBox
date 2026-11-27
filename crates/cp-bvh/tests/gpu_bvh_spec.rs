//! Live RTX 4090 Laptop GPU TDD spec for 64-lane parallel ray-AABB traversal.

use cp_bvh::{
    Aabb, Ray, Triangle, build_gpu_aabb64_ir, build_gpu_tri64_ir, intersect_aabb, intersect_box4,
    intersect_triangle, sort_box4_hits,
};
use cp_ir::{emit_spirv, pair_wave64_for_wave32};
use cp_vk_sys::ComputeDevice;

fn build_aabb_ssbo(ray: Ray, boxes: &[Aabb]) -> Vec<u32> {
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
    for b in boxes {
        for v in [b.min[0], b.min[1], b.min[2], b.max[0], b.max[1], b.max[2]] {
            ssbo.push(v.to_bits());
        }
    }
    ssbo.resize(392 + 64, 0);
    ssbo
}

fn build_tri_ssbo(ray: Ray, tris: &[Triangle]) -> Vec<u32> {
    let mut ssbo = vec![
        ray.origin[0].to_bits(),
        ray.origin[1].to_bits(),
        ray.origin[2].to_bits(),
        ray.t_max.to_bits(),
        ray.dir[0].to_bits(),
        ray.dir[1].to_bits(),
        ray.dir[2].to_bits(),
        0,
    ];
    for t in tris {
        for v in [t.v0, t.v1, t.v2].into_iter().flatten() {
            ssbo.push(v.to_bits());
        }
    }
    ssbo.resize(584 + 64 * 3, 0);
    ssbo
}

#[test]
fn gpu_aabb64_kernel_matches_cpu_oracle_bit_exact() -> Result<(), String> {
    let ray = Ray {
        origin: [0.0, 0.0, -2.0],
        dir: [0.0, 0.0, 1.0],
        t_max: 100.0,
    };
    let boxes: Vec<Aabb> = (0u8..64)
        .map(|i| {
            let z = f32::from(i) * 1.5;
            let x_off = if i % 3 == 0 { 10.0 } else { -1.0 };
            Aabb {
                min: [x_off, -1.0, z],
                max: [x_off + 2.0, 1.0, z + 1.0],
            }
        })
        .collect();

    let ssbo = build_aabb_ssbo(ray, &boxes);
    let spirv = emit_spirv(&pair_wave64_for_wave32(&build_gpu_aabb64_ir()));
    let dev = ComputeDevice::new().map_err(|e| e.to_string())?;
    let out = dev.dispatch_u32(&spirv, &ssbo, 1).map_err(|e| e.to_string())?;

    for (idx, &aabb) in boxes.iter().enumerate() {
        let expected = intersect_aabb(ray, aabb).unwrap_or(-1.0_f32);
        let got = f32::from_bits(out[392 + idx]);
        assert_eq!(got.to_bits(), expected.to_bits(), "box {idx} mismatch");
    }
    let gpu_box4 = [
        f32::from_bits(out[392]),
        f32::from_bits(out[393]),
        f32::from_bits(out[394]),
        f32::from_bits(out[395]),
    ];
    assert_eq!(
        sort_box4_hits(gpu_box4),
        intersect_box4(ray, [boxes[0], boxes[1], boxes[2], boxes[3]])
    );
    Ok(())
}

#[test]
fn gpu_tri64_kernel_matches_cpu_moller_trumbore_on_gpu() -> Result<(), String> {
    let ray = Ray {
        origin: [0.25, 0.25, -1.0],
        dir: [0.0, 0.0, 1.0],
        t_max: 100.0,
    };
    let tris: Vec<Triangle> = (0u8..64)
        .map(|i| {
            let z = f32::from(i) * 1.25 + 0.5;
            let x_off = if i % 4 == 0 { 5.0 } else { 0.0 };
            Triangle {
                v0: [x_off, 0.0, z],
                v1: [x_off + 1.0, 0.0, z],
                v2: [x_off, 1.0, z],
            }
        })
        .collect();

    let ssbo = build_tri_ssbo(ray, &tris);
    let spirv = emit_spirv(&pair_wave64_for_wave32(&build_gpu_tri64_ir()));
    let dev = ComputeDevice::new().map_err(|e| e.to_string())?;
    let out = dev.dispatch_u32(&spirv, &ssbo, 1).map_err(|e| e.to_string())?;

    for (idx, &tri) in tris.iter().enumerate() {
        let got_t = f32::from_bits(out[584 + idx * 3]);
        match intersect_triangle(ray, tri) {
            Some(hit) => {
                let got_u = f32::from_bits(out[584 + idx * 3 + 1]);
                let got_v = f32::from_bits(out[584 + idx * 3 + 2]);
                assert!((got_t - hit.t).abs() < 1e-5, "tri {idx} t mismatch");
                assert!((got_u - hit.u).abs() < 1e-5, "tri {idx} u mismatch");
                assert!((got_v - hit.v).abs() < 1e-5, "tri {idx} v mismatch");
            }
            None => assert!(got_t < 0.0, "tri {idx}: expected miss, got t={got_t}"),
        }
    }
    Ok(())
}
