//! Pure RDNA 2 `image_bvh_intersect_ray` ray-AABB and ray-triangle oracle.
//!
//! Serves as the deterministic mathematical reference for both inline SPIR-V
//! BVH traversal and hardware `VK_KHR_ray_query` validation on Ada RT cores.

mod gpu_aabb;
mod gpu_tri;

pub use gpu_aabb::build_gpu_aabb64_ir;
pub use gpu_tri::{build_gpu_tri64_ir, sort_box4_hits};

/// 3D ray used by RDNA 2 BVH intersection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Ray origin `(x, y, z)`.
    pub origin: [f32; 3],
    /// Ray direction `(dx, dy, dz)`.
    pub dir: [f32; 3],
    /// Maximum valid hit distance `t_max`.
    pub t_max: f32,
}

/// Axis-aligned bounding box `[min, max]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Minimum corner `(x, y, z)`.
    pub min: [f32; 3],
    /// Maximum corner `(x, y, z)`.
    pub max: [f32; 3],
}

/// Triangle defined by three vertices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    /// Vertex 0.
    pub v0: [f32; 3],
    /// Vertex 1.
    pub v1: [f32; 3],
    /// Vertex 2.
    pub v2: [f32; 3],
}

/// Result of a ray-triangle intersection (`t`, barycentric `u`, `v`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriHit {
    /// Hit distance along the ray.
    pub t: f32,
    /// Barycentric coordinate `u`.
    pub u: f32,
    /// Barycentric coordinate `v`.
    pub v: f32,
}

/// Intersects `ray` against `aabb`, returning entry distance `t_near` if hit.
#[must_use]
pub fn intersect_aabb(ray: Ray, aabb: Aabb) -> Option<f32> {
    let mut t_min = 0.0_f32;
    let mut t_max = ray.t_max;
    for axis in 0..3 {
        let inv_d = 1.0_f32 / ray.dir[axis];
        let t0 = (aabb.min[axis] - ray.origin[axis]) * inv_d;
        let t1 = (aabb.max[axis] - ray.origin[axis]) * inv_d;
        let (lo, hi) = if t0 <= t1 { (t0, t1) } else { (t1, t0) };
        t_min = t_min.max(lo);
        t_max = t_max.min(hi);
        if t_min > t_max {
            return None;
        }
    }
    Some(t_min)
}

/// Intersects `ray` against 4 child AABBs, returning hitting child indices
/// sorted front-to-back by `t_near` (matching RDNA 2 `box_sort_heuristic`).
#[must_use]
pub fn intersect_box4(ray: Ray, boxes: [Aabb; 4]) -> Vec<u8> {
    let mut hits: Vec<(u8, f32)> = Vec::with_capacity(4);
    for (idx, aabb) in boxes.into_iter().enumerate() {
        if let (Some(t), Ok(child)) = (intersect_aabb(ray, aabb), u8::try_from(idx)) {
            hits.push((child, t));
        }
    }
    hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    hits.into_iter().map(|(child, _)| child).collect()
}

/// Intersects `ray` against `tri`, returning [`TriHit`] if within `[0, t_max]`.
#[must_use]
pub fn intersect_triangle(ray: Ray, tri: Triangle) -> Option<TriHit> {
    let e1 = sub3(tri.v1, tri.v0);
    let e2 = sub3(tri.v2, tri.v0);
    let pvec = cross3(ray.dir, e2);
    let det = dot3(e1, pvec);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv_det = 1.0_f32 / det;
    let tvec = sub3(ray.origin, tri.v0);
    let u = dot3(tvec, pvec) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qvec = cross3(tvec, e1);
    let v = dot3(ray.dir, qvec) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot3(e2, qvec) * inv_det;
    (0.0..=ray.t_max).contains(&t).then_some(TriHit { t, u, v })
}

/// Fast shadow-ray occlusion test returning `true` on the first hitting triangle.
#[must_use]
pub fn trace_shadow_any_hit(ray: Ray, tris: &[Triangle]) -> bool {
    tris.iter().any(|&tri| intersect_triangle(ray, tri).is_some())
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
