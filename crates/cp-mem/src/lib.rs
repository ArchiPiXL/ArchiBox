//! Pure 64 KiB page-granular dirty tracking and rolling frame-time telemetry.

pub mod addrlib;
pub mod bcpack;
mod telemetry;
mod tracker;

pub use addrlib::{
    MipLayout, SurfaceLayout, SwizzleMode, TextureDesc, compute_surface_layout, detile_2d,
    swizzle_offset_2d, tile_2d, tile_block_dims,
};
pub use bcpack::{BcFormat, RansModel, bcpack_decode_blocks, bcpack_encode_blocks};
pub use telemetry::FrameTimeStats;
pub use tracker::PageTracker;

/// Xbox Series physical page granule (64 KiB).
pub const PAGE_SIZE: u64 = 65_536;
