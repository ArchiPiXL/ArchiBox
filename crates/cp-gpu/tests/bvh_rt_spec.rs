//! Tests for `XboxBvhBuilder.dll` BLAS construction and ray-query intersection (`RT-01`).

use cp_gpu::bvh::{Blas, Ray, Triangle};

#[test]
fn blas_builds_and_traces_closest_and_any_hit_accurately() -> Result<(), Box<dyn std::error::Error>> {
    let tris = [
        // Triangle 0 at z = 5.0 (farther)
        Triangle {
            v0: [-1.0, -1.0, 5.0],
            v1: [1.0, -1.0, 5.0],
            v2: [0.0, 1.0, 5.0],
        },
        // Triangle 1 at z = 2.0 (closer)
        Triangle {
            v0: [-1.0, -1.0, 2.0],
            v1: [1.0, -1.0, 2.0],
            v2: [0.0, 1.0, 2.0],
        },
        // Triangle 2 off to the side
        Triangle {
            v0: [10.0, 0.0, 3.0],
            v1: [12.0, 0.0, 3.0],
            v2: [11.0, 2.0, 3.0],
        },
    ];
    let blas = Blas::build(&tris);
    assert!(blas.node_count() >= 3);

    let center_ray = Ray {
        origin: [0.0, 0.0, 0.0],
        dir: [0.0, 0.0, 1.0],
        t_min: 0.001,
        t_max: 100.0,
    };
    let hit = blas.trace_closest(center_ray).ok_or("expected hit")?;
    assert_eq!(hit.tri_idx, 1);
    assert!((hit.t - 2.0).abs() < 1e-5);
    assert!(blas.trace_any_hit(center_ray));

    let miss_ray = Ray {
        origin: [0.0, 50.0, 0.0],
        dir: [0.0, 0.0, 1.0],
        t_min: 0.001,
        t_max: 100.0,
    };
    assert!(blas.trace_closest(miss_ray).is_none());
    assert!(!blas.trace_any_hit(miss_ray));
    Ok(())
}
