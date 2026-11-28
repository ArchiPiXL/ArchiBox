//! Pure zero-`unsafe` BLAS BVH acceleration-structure builder & ray-query oracle (`RT-01`).
//!
//! Backs `XboxBvhBuilder.dll` / `BuildRaytracingAccelerationStructure` interception and
//! provides a bit-exact reference oracle for `VK_KHR_ray_query` intersection tests.

/// Axis-aligned bounding box in 3D world/object space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Minimum `(x, y, z)` corner.
    pub min: [f32; 3],
    /// Maximum `(x, y, z)` corner.
    pub max: [f32; 3],
}

impl Aabb {
    /// Returns an empty inverted AABB ready for [`Self::grow_point`].
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
        }
    }

    /// Expands this box to enclose point `p`.
    pub fn grow_point(&mut self, p: [f32; 3]) {
        for i in 0..3 {
            self.min[i] = self.min[i].min(p[i]);
            self.max[i] = self.max[i].max(p[i]);
        }
    }

    /// Returns the union of `self` and `other`.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        Self {
            min: [
                self.min[0].min(other.min[0]),
                self.min[1].min(other.min[1]),
                self.min[2].min(other.min[2]),
            ],
            max: [
                self.max[0].max(other.max[0]),
                self.max[1].max(other.max[1]),
                self.max[2].max(other.max[2]),
            ],
        }
    }

    /// Returns the index (`0`, `1`, or `2`) of the longest axis.
    #[must_use]
    pub fn longest_axis(self) -> usize {
        let ex = self.max[0] - self.min[0];
        let ey = self.max[1] - self.min[1];
        let ez = self.max[2] - self.min[2];
        if ex >= ey && ex >= ez {
            0
        } else if ey >= ez {
            1
        } else {
            2
        }
    }

    /// Slab-method ray-AABB intersection test within `[ray.t_min, t_max]`.
    #[must_use]
    pub fn intersects(self, ray: Ray, mut t_max: f32) -> bool {
        let mut t_min = ray.t_min;
        for i in 0..3 {
            let inv_d = 1.0 / ray.dir[i];
            let mut t0 = (self.min[i] - ray.origin[i]) * inv_d;
            let mut t1 = (self.max[i] - ray.origin[i]) * inv_d;
            if inv_d < 0.0 {
                core::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
            if t_max < t_min {
                return false;
            }
        }
        true
    }
}

/// 3D triangle primitive submitted to `BuildRaytracingAccelerationStructure`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    /// First vertex position.
    pub v0: [f32; 3],
    /// Second vertex position.
    pub v1: [f32; 3],
    /// Third vertex position.
    pub v2: [f32; 3],
}

impl Triangle {
    /// Computes the tight [`Aabb`] enclosing this triangle.
    #[must_use]
    pub fn bounds(self) -> Aabb {
        let mut b = Aabb::empty();
        b.grow_point(self.v0);
        b.grow_point(self.v1);
        b.grow_point(self.v2);
        b
    }

    /// Computes the triangle centroid.
    #[must_use]
    pub fn centroid(self) -> [f32; 3] {
        [
            (self.v0[0] + self.v1[0] + self.v2[0]) / 3.0,
            (self.v0[1] + self.v1[1] + self.v2[1]) / 3.0,
            (self.v0[2] + self.v1[2] + self.v2[2]) / 3.0,
        ]
    }
}

/// Ray query descriptor (`origin + t * dir` for `t in [t_min, t_max]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Ray origin.
    pub origin: [f32; 3],
    /// Ray direction (need not be unit length).
    pub dir: [f32; 3],
    /// Minimum valid hit distance.
    pub t_min: f32,
    /// Maximum valid hit distance.
    pub t_max: f32,
}

/// Closest-hit ray-triangle intersection result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    /// Parametric distance along the ray.
    pub t: f32,
    /// Original triangle index in the BLAS input slice.
    pub tri_idx: u32,
    /// Barycentric `u` coordinate.
    pub u: f32,
    /// Barycentric `v` coordinate.
    pub v: f32,
}

/// Internal or leaf node of a binary BVH tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BvhNodeKind {
    /// Internal node with left/right child indices.
    Internal {
        /// Left child node index.
        left: u32,
        /// Right child node index.
        right: u32,
    },
    /// Leaf node storing a slice of triangle indices `[start..start + count]`.
    Leaf {
        /// Starting index into [`Blas::indices`].
        start: u32,
        /// Number of triangles in this leaf.
        count: u32,
    },
}

/// Single node inside a built [`Blas`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BvhNode {
    /// Bounding box enclosing all primitives under this node.
    pub bounds: Aabb,
    /// Internal child pointers or leaf triangle range.
    pub kind: BvhNodeKind,
}

/// Bottom-Level Acceleration Structure (BLAS) built from triangle geometry.
#[derive(Debug, Clone)]
pub struct Blas {
    triangles: Vec<Triangle>,
    indices: Vec<u32>,
    nodes: Vec<BvhNode>,
}

impl Blas {
    /// Builds a binary BVH over `triangles` using longest-axis median splitting.
    #[must_use]
    pub fn build(triangles: &[Triangle]) -> Self {
        let mut indices: Vec<u32> = (0..u32::try_from(triangles.len()).unwrap_or(0)).collect();
        let mut nodes = Vec::with_capacity(triangles.len().saturating_mul(2).max(1));
        if !indices.is_empty() {
            build_node(triangles, &mut indices, 0, triangles.len(), &mut nodes);
        }
        Self {
            triangles: triangles.to_vec(),
            indices,
            nodes,
        }
    }

    /// Returns the total number of BVH nodes built.
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Traces `ray` and returns the closest triangle intersection, if any.
    #[must_use]
    pub fn trace_closest(&self, ray: Ray) -> Option<RayHit> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best: Option<RayHit> = None;
        let mut t_max = ray.t_max;
        let mut stack = vec![0usize];
        while let Some(idx) = stack.pop() {
            let node = self.nodes[idx];
            if !node.bounds.intersects(ray, t_max) {
                continue;
            }
            match node.kind {
                BvhNodeKind::Internal { left, right } => {
                    stack.push(right as usize);
                    stack.push(left as usize);
                }
                BvhNodeKind::Leaf { start, count } => {
                    let s = start as usize;
                    for &tri_id in &self.indices[s..s + count as usize] {
                        if let Some(hit) = intersect_tri(self.triangles[tri_id as usize], tri_id, ray, t_max) {
                            t_max = hit.t;
                            best = Some(hit);
                        }
                    }
                }
            }
        }
        best
    }

    /// Traces a shadow ray and returns `true` on the first occluding hit (`trace_any_hit`).
    #[must_use]
    pub fn trace_any_hit(&self, ray: Ray) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let mut stack = vec![0usize];
        while let Some(idx) = stack.pop() {
            let node = self.nodes[idx];
            if !node.bounds.intersects(ray, ray.t_max) {
                continue;
            }
            match node.kind {
                BvhNodeKind::Internal { left, right } => {
                    stack.push(right as usize);
                    stack.push(left as usize);
                }
                BvhNodeKind::Leaf { start, count } => {
                    let s = start as usize;
                    for &tri_id in &self.indices[s..s + count as usize] {
                        if intersect_tri(self.triangles[tri_id as usize], tri_id, ray, ray.t_max)
                            .is_some()
                        {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

fn build_node(
    tris: &[Triangle],
    indices: &mut [u32],
    start: usize,
    end: usize,
    nodes: &mut Vec<BvhNode>,
) -> u32 {
    let mut bounds = Aabb::empty();
    let mut centroid_bounds = Aabb::empty();
    for &id in &indices[start..end] {
        let tri = tris[id as usize];
        bounds = bounds.union(tri.bounds());
        centroid_bounds.grow_point(tri.centroid());
    }
    let count = end - start;
    let node_idx = u32::try_from(nodes.len()).unwrap_or(0);
    if count <= 2 {
        nodes.push(BvhNode {
            bounds,
            kind: BvhNodeKind::Leaf {
                start: u32::try_from(start).unwrap_or(0),
                count: u32::try_from(count).unwrap_or(0),
            },
        });
        return node_idx;
    }
    let axis = centroid_bounds.longest_axis();
    indices[start..end].sort_by(|&a, &b| {
        tris[a as usize].centroid()[axis].total_cmp(&tris[b as usize].centroid()[axis])
    });
    let mid = start + count / 2;
    nodes.push(BvhNode {
        bounds,
        kind: BvhNodeKind::Internal { left: 0, right: 0 },
    });
    let left = build_node(tris, indices, start, mid, nodes);
    let right = build_node(tris, indices, mid, end, nodes);
    nodes[node_idx as usize].kind = BvhNodeKind::Internal { left, right };
    node_idx
}

fn intersect_tri(tri: Triangle, tri_idx: u32, ray: Ray, t_max: f32) -> Option<RayHit> {
    let e1 = sub3(tri.v1, tri.v0);
    let e2 = sub3(tri.v2, tri.v0);
    let pvec = cross3(ray.dir, e2);
    let det = dot3(e1, pvec);
    if det.abs() < 1e-7 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tv = sub3(ray.origin, tri.v0);
    let u = dot3(tv, pvec) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qvec = cross3(tv, e1);
    let v = dot3(ray.dir, qvec) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let dist = dot3(e2, qvec) * inv_det;
    (dist >= ray.t_min && dist <= t_max).then_some(RayHit {
        t: dist,
        tri_idx,
        u,
        v,
    })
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
