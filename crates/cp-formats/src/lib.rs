//! Pure Xbox Series texture tiling/detiling math, `BCPack` rANS, and GPU compute detilers.

mod gpu_detile;
mod macro_tile;
pub mod rans;
mod tiling;

pub use gpu_detile::build_gpu_detile_microtile_ir;
pub use macro_tile::{
    MACRO_TILE_64KB_TEXELS, MacroTileMode, build_gpu_detile_64kb_ir, detile_64kb_u32,
    swizzle_64kb_index, tile_64kb_u32,
};
pub use tiling::{detile_256b_u32, swizzle_256b_index, tile_256b_u32};

/// 2D texture surface dimensions in texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceDims {
    /// Width in texels (must be a multiple of 8 for 256B micro-tiles).
    pub width: u32,
    /// Height in texels (must be a multiple of 8 for 256B micro-tiles).
    pub height: u32,
}
