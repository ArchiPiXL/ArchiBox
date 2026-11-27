//! Pure Xbox 256-byte (8x8 `u32` Morton) micro-tile addressing and CPU reference.

use crate::SurfaceDims;

/// Computes the 256-byte (8x8 `u32` Morton) tiled element index for `(x, y)`.
#[must_use]
pub const fn swizzle_256b_index(dims: SurfaceDims, x: u32, y: u32) -> usize {
    let tiles_x = dims.width / 8;
    let tile_idx = (y / 8) * tiles_x + (x / 8);
    let lx = x & 7;
    let ly = y & 7;
    let morton = (lx & 1)
        | ((ly & 1) << 1)
        | ((lx & 2) << 1)
        | ((ly & 2) << 2)
        | ((lx & 4) << 2)
        | ((ly & 4) << 3);
    ((tile_idx * 64) + morton) as usize
}

/// Swizzles a linear `u32` texture into Xbox 256-byte micro-tiled layout.
#[must_use]
pub fn tile_256b_u32(linear: &[u32], dims: SurfaceDims) -> Vec<u32> {
    let total = (dims.width as usize) * (dims.height as usize);
    let mut tiled = vec![0u32; total];
    for y in 0..dims.height {
        for x in 0..dims.width {
            let lin_idx = (y * dims.width + x) as usize;
            let dst_idx = swizzle_256b_index(dims, x, y);
            if let (Some(&val), Some(slot)) = (linear.get(lin_idx), tiled.get_mut(dst_idx)) {
                *slot = val;
            }
        }
    }
    tiled
}

/// Detiles an Xbox 256-byte micro-tiled `u32` texture back to linear layout.
#[must_use]
pub fn detile_256b_u32(tiled: &[u32], dims: SurfaceDims) -> Vec<u32> {
    let total = (dims.width as usize) * (dims.height as usize);
    let mut linear = vec![0u32; total];
    for y in 0..dims.height {
        for x in 0..dims.width {
            let src_idx = swizzle_256b_index(dims, x, y);
            let lin_idx = (y * dims.width + x) as usize;
            if let (Some(&val), Some(slot)) = (tiled.get(src_idx), linear.get_mut(lin_idx)) {
                *slot = val;
            }
        }
    }
    linear
}
