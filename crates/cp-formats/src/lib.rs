//! Pure Xbox Series texture tiling/detiling math and GPU compute detiler.

mod gpu_detile;
mod tiling;

pub use gpu_detile::build_gpu_detile_microtile_ir;
pub use tiling::{detile_256b_u32, swizzle_256b_index, tile_256b_u32};

/// 2D texture surface dimensions in texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceDims {
    /// Width in texels (must be a multiple of 8 for 256B micro-tiles).
    pub width: u32,
    /// Height in texels (must be a multiple of 8 for 256B micro-tiles).
    pub height: u32,
}
