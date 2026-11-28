//! AMD GFX10 (RDNA 2) `AddrLib` texture swizzle equations (`64KB_S`, `64KB_D`, `64KB_S_X`, `64KB_D_X`) (`FMT-01`).

/// AMD GFX10 hardware swizzle mode (`ADDR_SW_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum SwizzleMode {
    /// Linear row-major layout.
    Linear = 0,
    /// 256-byte standard micro-tile (`256B_S`).
    Sw256BS = 1,
    /// 256-byte display micro-tile (`256B_D`).
    Sw256BD = 2,
    /// 4 KiB standard tile (`4KB_S`).
    Sw4KBS = 5,
    /// 4 KiB display tile (`4KB_D`).
    Sw4KBD = 6,
    /// 64 KiB standard tile (`64KB_S`).
    Sw64KBS = 9,
    /// 64 KiB display tile (`64KB_D`).
    Sw64KBD = 10,
    /// 64 KiB standard XOR-swizzled tile (`64KB_S_X`).
    Sw64KBSX = 25,
    /// 64 KiB display XOR-swizzled tile (`64KB_D_X`).
    Sw64KBDX = 26,
}

impl SwizzleMode {
    /// Returns `log2(block_bytes)` (`0` for linear, `8` for 256B, `12` for 4KB, `16` for 64KB).
    #[must_use]
    pub const fn block_log2(self) -> u32 {
        match self {
            Self::Linear => 0,
            Self::Sw256BS | Self::Sw256BD => 8,
            Self::Sw4KBS | Self::Sw4KBD => 12,
            Self::Sw64KBS | Self::Sw64KBD | Self::Sw64KBSX | Self::Sw64KBDX => 16,
        }
    }

    /// Returns `true` for display-ordered (`_D` / `_D_X`) modes.
    #[must_use]
    pub const fn is_display(self) -> bool {
        matches!(self, Self::Sw256BD | Self::Sw4KBD | Self::Sw64KBD | Self::Sw64KBDX)
    }

    /// Returns `true` for XOR-pipe-bank-swizzled (`_X`) modes.
    #[must_use]
    pub const fn is_xor(self) -> bool {
        matches!(self, Self::Sw64KBSX | Self::Sw64KBDX)
    }
}

/// Texture surface geometry and element stride (texels, or 4×4 blocks for BC1–BC7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureDesc {
    /// Width in elements (texels, or 4×4 blocks for `BCn`).
    pub width: u32,
    /// Height in elements (texels, or 4×4 blocks for `BCn`).
    pub height: u32,
    /// Depth slices (`1` for 2D textures).
    pub depth: u32,
    /// Number of mipmap levels (`>= 1`).
    pub mip_levels: u32,
    /// Number of array slices (`>= 1`).
    pub array_slices: u32,
    /// Bytes per element (`1, 2, 4, 8, 16`; BC1/BC4 = `8`, BC2/BC3/BC5/BC6H/BC7 = `16`).
    pub bpp: u32,
    /// Hardware swizzle mode.
    pub swizzle: SwizzleMode,
}

/// Computed per-mip layout metadata inside a tiled surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MipLayout {
    /// Byte offset of this mip level within a single array slice.
    pub offset: usize,
    /// Width of this mip in elements.
    pub width: u32,
    /// Height of this mip in elements.
    pub height: u32,
    /// Aligned row pitch in elements.
    pub pitch_elements: u32,
    /// Total byte size of this mip level.
    pub size_bytes: usize,
}

/// Complete GFX10 surface allocation layout across all mips and array slices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceLayout {
    /// Total allocation size in bytes.
    pub total_bytes: usize,
    /// Required base address alignment in bytes (`256`, `4096`, or `65536`).
    pub base_align: usize,
    /// Byte stride between consecutive array slices.
    pub slice_bytes: usize,
    /// Per-mip layout table (length `== desc.mip_levels`).
    pub mips: Vec<MipLayout>,
}

/// Returns `(tile_width_elements, tile_height_elements)` for a GFX10 tile block and `bpp`.
#[must_use]
pub const fn tile_block_dims(swizzle: SwizzleMode, bpp: u32) -> (u32, u32) {
    let blk_log2 = swizzle.block_log2();
    if blk_log2 == 0 {
        return (1, 1);
    }
    let bpp_safe = if bpp == 0 { 1 } else { bpp };
    let bpp_log2 = bpp_safe.trailing_zeros();
    let elem_log2 = blk_log2.saturating_sub(bpp_log2);
    let w_bits = elem_log2.div_ceil(2);
    let h_bits = elem_log2 / 2;
    (1u32 << w_bits, 1u32 << h_bits)
}

/// Computes GFX10 tiled surface allocation size, alignment, and per-mip offsets.
#[must_use]
pub fn compute_surface_layout(desc: &TextureDesc) -> SurfaceLayout {
    let bpp = desc.bpp.max(1);
    let (tw, th) = tile_block_dims(desc.swizzle, bpp);
    let block_bytes = 1usize << desc.swizzle.block_log2();
    let base_align = block_bytes.max(256);
    let mip_count = desc.mip_levels.max(1);
    let mut mips = Vec::with_capacity(mip_count as usize);
    let mut cursor = 0usize;

    for level in 0..mip_count {
        let w = (desc.width >> level).max(1);
        let h = (desc.height >> level).max(1);
        let pitch = w.div_ceil(tw) * tw;
        let aligned_h = h.div_ceil(th) * th;
        let raw_bytes = (pitch as usize)
            .saturating_mul(aligned_h as usize)
            .saturating_mul(bpp as usize)
            .saturating_mul(desc.depth.max(1) as usize);
        let size_bytes = raw_bytes.div_ceil(block_bytes) * block_bytes;
        mips.push(MipLayout {
            offset: cursor,
            width: w,
            height: h,
            pitch_elements: pitch,
            size_bytes,
        });
        cursor = cursor.saturating_add(size_bytes);
    }
    let slice_bytes = cursor.div_ceil(base_align) * base_align;
    let total_bytes = slice_bytes.saturating_mul(desc.array_slices.max(1) as usize);
    SurfaceLayout {
        total_bytes,
        base_align,
        slice_bytes,
        mips,
    }
}

/// Computes the byte offset of element `(x, y)` inside mip 0 of a GFX10 tiled 2D surface.
#[must_use]
pub fn swizzle_offset_2d(desc: &TextureDesc, x: u32, y: u32) -> usize {
    let bpp = desc.bpp.max(1);
    let (tw, th) = tile_block_dims(desc.swizzle, bpp);
    if desc.swizzle == SwizzleMode::Linear {
        return ((y as usize) * (desc.width.max(1) as usize) + (x as usize)) * (bpp as usize);
    }
    let tiles_per_row = desc.width.max(1).div_ceil(tw);
    let tx = x / tw;
    let ty = y / th;
    let lx = x % tw;
    let ly = y % th;
    let tile_idx = (ty as usize) * (tiles_per_row as usize) + (tx as usize);
    let tile_bytes = (tw as usize) * (th as usize) * (bpp as usize);
    let in_tile_elem = morton_index(lx, ly, tw.trailing_zeros(), th.trailing_zeros(), desc.swizzle);
    tile_idx * tile_bytes + in_tile_elem * (bpp as usize)
}

fn morton_index(lx: u32, ly: u32, w_bits: u32, h_bits: u32, swizzle: SwizzleMode) -> usize {
    let mut idx = 0u32;
    let mut bit = 0u32;
    let max_bits = w_bits.max(h_bits);
    let swap_xy = swizzle.is_display();
    for i in 0..max_bits {
        let (first, first_ok, second, second_ok) = if swap_xy {
            (ly, i < h_bits, lx, i < w_bits)
        } else {
            (lx, i < w_bits, ly, i < h_bits)
        };
        if first_ok {
            idx |= ((first >> i) & 1) << bit;
            bit += 1;
        }
        if second_ok {
            idx |= ((second >> i) & 1) << bit;
            bit += 1;
        }
    }
    if swizzle.is_xor() && bit >= 6 {
        let bank_xor = ((lx >> 3) ^ (ly >> 3)) & 0x3;
        idx ^= bank_xor << (bit - 2);
    }
    idx as usize
}

/// Tiles a linear 2D element buffer (`width * height * bpp` bytes) into GFX10 swizzled layout.
#[must_use]
pub fn tile_2d(desc: &TextureDesc, linear: &[u8]) -> Vec<u8> {
    let layout = compute_surface_layout(desc);
    let mut tiled = vec![0u8; layout.mips[0].size_bytes];
    let bpp = desc.bpp.max(1) as usize;
    for y in 0..desc.height {
        for x in 0..desc.width {
            let src = ((y as usize) * (desc.width as usize) + (x as usize)) * bpp;
            let dst = swizzle_offset_2d(desc, x, y);
            if src + bpp <= linear.len() && dst + bpp <= tiled.len() {
                tiled[dst..dst + bpp].copy_from_slice(&linear[src..src + bpp]);
            }
        }
    }
    tiled
}

/// Detiles a GFX10 swizzled 2D surface back into tightly packed linear rows.
#[must_use]
pub fn detile_2d(desc: &TextureDesc, tiled: &[u8]) -> Vec<u8> {
    let bpp = desc.bpp.max(1) as usize;
    let mut linear = vec![0u8; (desc.width as usize) * (desc.height as usize) * bpp];
    for y in 0..desc.height {
        for x in 0..desc.width {
            let src = swizzle_offset_2d(desc, x, y);
            let dst = ((y as usize) * (desc.width as usize) + (x as usize)) * bpp;
            if src + bpp <= tiled.len() && dst + bpp <= linear.len() {
                linear[dst..dst + bpp].copy_from_slice(&tiled[src..src + bpp]);
            }
        }
    }
    linear
}
