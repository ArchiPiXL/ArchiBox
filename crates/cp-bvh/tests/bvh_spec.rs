//! TDD specs for `cp-bvh` (RDNA 2 ray-box4 sorting & ray-triangle intersection).

use cp_bvh::{
    Aabb, Ray, Triangle, intersect_aabb, intersect_box4, intersect_triangle, trace_shadow_any_hit,
};

#[test]
fn ray_aabb_hits_and_misses_accurately() {
    let ray = Ray {
        origin: [0.0, 0.0, -5.0],
        dir: [0.0, 0.0, 1.0],
        t_max: 100.0,
    };
    let hit_box = Aabb {
        min: [-1.0, -1.0, 0.0],
        max: [1.0, 1.0, 2.0],
    };
    let miss_box = Aabb {
        min: [5.0, 5.0, 0.0],
        max: [6.0, 6.0, 2.0],
    };
    assert_eq!(intersect_aabb(ray, hit_box), Some(5.0));
    assert_eq!(intersect_aabb(ray, miss_box), None);
}

#[test]
fn box4_returns_hitting_children_sorted_front_to_back() {
    let ray = Ray {
        origin: [0.0, 0.0, 0.0],
        dir: [0.0, 0.0, 1.0],
        t_max: 50.0,
    };
    let boxes = [
        Aabb {
            min: [-1.0, -1.0, 20.0],
            max: [1.0, 1.0, 22.0],
        }, // child 0: t=20
        Aabb {
            min: [10.0, 10.0, 1.0],
            max: [12.0, 12.0, 2.0],
        }, // child 1: miss
        Aabb {
            min: [-1.0, -1.0, 5.0],
            max: [1.0, 1.0, 6.0],
        }, // child 2: t=5
        Aabb {
            min: [-1.0, -1.0, 12.0],
            max: [1.0, 1.0, 14.0],
        }, // child 3: t=12
    ];
    assert_eq!(intersect_box4(ray, boxes), vec![2, 3, 0]);
}

#[test]
fn ray_triangle_computes_exact_t_and_barycentrics() {
    let ray = Ray {
        origin: [0.25, 0.25, -4.0],
        dir: [0.0, 0.0, 1.0],
        t_max: 10.0,
    };
    let tri = Triangle {
        v0: [0.0, 0.0, 0.0],
        v1: [1.0, 0.0, 0.0],
        v2: [0.0, 1.0, 0.0],
    };
    let hit = intersect_triangle(ray, tri);
    assert!(hit.is_some());
    if let Some(h) = hit {
        assert!((h.t - 4.0).abs() < 1e-6);
        assert!((h.u - 0.25).abs() < 1e-6);
        assert!((h.v - 0.25).abs() < 1e-6);
    }

    let miss_ray = Ray {
        origin: [0.8, 0.8, -4.0],
        dir: [0.0, 0.0, 1.0],
        t_max: 10.0,
    };
    assert_eq!(intersect_triangle(miss_ray, tri), None);
}

#[test]
fn shadow_any_hit_returns_true_on_first_occluder_and_false_when_clear() {
    let ray = Ray {
        origin: [0.2, 0.2, -5.0],
        dir: [0.0, 0.0, 1.0],
        t_max: 10.0,
    };
    let far_miss = Triangle {
        v0: [5.0, 5.0, 0.0],
        v1: [6.0, 5.0, 0.0],
        v2: [5.0, 6.0, 0.0],
    };
    let occluder = Triangle {
        v0: [0.0, 0.0, 2.0],
        v1: [1.0, 0.0, 2.0],
        v2: [0.0, 1.0, 2.0],
    };
    assert!(!trace_shadow_any_hit(ray, &[far_miss]));
    assert!(trace_shadow_any_hit(ray, &[far_miss, occluder]));

    let short_ray = Ray { t_max: 3.0, ..ray };
    assert!(!trace_shadow_any_hit(short_ray, &[occluder]));
}
