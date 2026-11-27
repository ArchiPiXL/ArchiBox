//! Pure Xbox Series 64 KiB macro-tile (`64KB_S` / `64KB_D`) CPU & GPU detilers.

use cp_ir::{IrOp, IrProgram, ValueId};

/// Texels per 64 KiB macro-tile for 32-bit (4-byte) formats (`128 * 128`).
pub const MACRO_TILE_64KB_TEXELS: usize = 16_384;

/// Xbox Series 64 KiB macro-tile swizzle layout mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroTileMode {
    /// Standard 2D Morton macro-tile (`64KB_S`).
    Standard64Kb,
    /// Display-swizzled 2D macro-tile with bank XOR (`64KB_D`).
    Display64Kb,
}

/// Maps `(x, y)` inside a `128x128` 64 KiB macro-tile to its tiled texel index.
#[must_use]
pub const fn swizzle_64kb_index(mode: MacroTileMode, x: u32, y: u32) -> usize {
    let x_eff = match mode {
        MacroTileMode::Standard64Kb => x & 0x7F,
        MacroTileMode::Display64Kb => (x ^ (y & 0x38)) & 0x7F,
    };
    (spread_7(x_eff) | (spread_7(y & 0x7F) << 1)) as usize
}

const fn spread_7(v: u32) -> u32 {
    let mut x = v & 0x7F;
    x = (x | (x << 4)) & 0x0F0F;
    x = (x | (x << 2)) & 0x3333;
    (x | (x << 1)) & 0x5555
}

/// Tiles a linear `128x128` `u32` surface into a 64 KiB macro-tile.
#[must_use]
pub fn tile_64kb_u32(linear: &[u32], mode: MacroTileMode) -> Vec<u32> {
    let mut tiled = vec![0u32; MACRO_TILE_64KB_TEXELS];
    for y in 0..128u32 {
        for x in 0..128u32 {
            let src = (y * 128 + x) as usize;
            let dst = swizzle_64kb_index(mode, x, y);
            if let Some(&px) = linear.get(src) {
                tiled[dst] = px;
            }
        }
    }
    tiled
}

/// Detiles a 64 KiB macro-tile back into a linear `128x128` `u32` surface.
#[must_use]
pub fn detile_64kb_u32(tiled: &[u32], mode: MacroTileMode) -> Vec<u32> {
    let mut linear = vec![0u32; MACRO_TILE_64KB_TEXELS];
    for y in 0..128u32 {
        for x in 0..128u32 {
            let src = swizzle_64kb_index(mode, x, y);
            let dst = (y * 128 + x) as usize;
            if let Some(&px) = tiled.get(src) {
                linear[dst] = px;
            }
        }
    }
    linear
}

/// Builds a pure `cp-ir` GPU compute shader that detiles one full 64 KiB
/// `64KB_S` or `64KB_D` macro-tile (`16,384` `u32` texels) from `ssbo[0..16384]`
/// into `ssbo[16384..32768]`. Dispatch with `workgroups = 256` (`local_size = [64, 1, 1]`).
#[must_use]
pub fn build_gpu_detile_64kb_ir(mode: MacroTileMode) -> IrProgram {
    let mut ops = Vec::new();
    let lane = push(&mut ops, IrOp::LaneId);
    let mask_7 = push(&mut ops, IrOp::ConstU32(0x7F));
    let x = push(&mut ops, IrOp::BitAnd(lane, mask_7));
    let c7 = push(&mut ops, IrOp::ConstU32(7));
    let y_raw = push(&mut ops, IrOp::ShrU(lane, c7));
    let y = push(&mut ops, IrOp::BitAnd(y_raw, mask_7));

    let x_eff = match mode {
        MacroTileMode::Standard64Kb => x,
        MacroTileMode::Display64Kb => {
            let m38 = push(&mut ops, IrOp::ConstU32(0x38));
            let y_hi = push(&mut ops, IrOp::BitAnd(y, m38));
            push(&mut ops, IrOp::BitXor(x, y_hi))
        }
    };
    let sx = emit_spread_7(&mut ops, x_eff);
    let sy = emit_spread_7(&mut ops, y);
    let c1 = push(&mut ops, IrOp::ConstU32(1));
    let sy_shifted = push(&mut ops, IrOp::Shl(sy, c1));
    let tiled_idx = push(&mut ops, IrOp::BitOr(sx, sy_shifted));

    let texel = push(&mut ops, IrOp::LoadU32(tiled_idx));
    let out_base = push(&mut ops, IrOp::ConstU32(16_384));
    let out_idx = push(&mut ops, IrOp::IAdd(out_base, lane));
    push(&mut ops, IrOp::StoreU32(out_idx, texel));
    push(&mut ops, IrOp::Return);

    IrProgram {
        ops,
        local_size: [64, 1, 1],
    }
}

fn emit_spread_7(ops: &mut Vec<IrOp>, v: ValueId) -> ValueId {
    let s1 = spread_step(ops, v, 4, 0x0F0F);
    let s2 = spread_step(ops, s1, 2, 0x3333);
    spread_step(ops, s2, 1, 0x5555)
}

fn spread_step(ops: &mut Vec<IrOp>, v: ValueId, shift: u32, mask: u32) -> ValueId {
    let sh = push(ops, IrOp::ConstU32(shift));
    let shifted = push(ops, IrOp::Shl(v, sh));
    let ored = push(ops, IrOp::BitOr(v, shifted));
    let m = push(ops, IrOp::ConstU32(mask));
    push(ops, IrOp::BitAnd(ored, m))
}

fn push(ops: &mut Vec<IrOp>, op: IrOp) -> ValueId {
    let id = ValueId(u32::try_from(ops.len()).unwrap_or(0));
    ops.push(op);
    id
}
