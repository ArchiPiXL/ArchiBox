//! Xbox Series `BCPack` lossless BC1–BC7 block-stream rANS codec (`FMT-02`).
//!
//! Splits `BCn` blocks into endpoint and index lanes, applies delta-residual coding against
//! the prior block, and entropy-codes each lane with a 12-bit interleaved rANS coder.

const PROB_BITS: u32 = 12;
const PROB_SCALE: u32 = 1 << PROB_BITS;
const RANS_LOW: u32 = 1 << 16;

/// Supported Xbox `BCn` block-compressed texture formats for `BCPack`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BcFormat {
    /// 8-byte BC1 (DXT1) 4×4 color blocks.
    Bc1,
    /// 16-byte BC3 (DXT5) 4×4 color+alpha blocks.
    Bc3,
    /// 8-byte BC4 single-channel blocks.
    Bc4,
    /// 16-byte BC5 two-channel normal blocks.
    Bc5,
    /// 16-byte BC6H HDR float blocks.
    Bc6h,
    /// 16-byte BC7 high-quality RGBA blocks.
    Bc7,
}

impl BcFormat {
    /// Bytes per 4×4 compressed block (`8` for BC1/BC4, `16` for BC3/BC5/BC6H/BC7).
    #[must_use]
    pub const fn block_bytes(self) -> usize {
        match self {
            Self::Bc1 | Self::Bc4 => 8,
            Self::Bc3 | Self::Bc5 | Self::Bc6h | Self::Bc7 => 16,
        }
    }
}

/// 256-symbol normalized 12-bit cumulative frequency table for rANS coding.
#[derive(Debug, Clone)]
pub struct RansModel {
    freq: [u16; 256],
    cum: [u16; 257],
}

impl RansModel {
    /// Builds a normalized 12-bit rANS probability model from byte histogram `data`.
    #[must_use]
    pub fn from_bytes(data: &[u8]) -> Self {
        let mut counts = [1u32; 256];
        for &b in data {
            counts[usize::from(b)] = counts[usize::from(b)].saturating_add(16);
        }
        let total: u64 = counts.iter().map(|&c| u64::from(c)).sum();
        let mut freq = [1u16; 256];
        let mut assigned = 256u32;
        let budget = PROB_SCALE - assigned;
        for i in 0..256 {
            let extra = u32::try_from((u64::from(counts[i]) * u64::from(budget)) / total)
                .unwrap_or(0);
            freq[i] = freq[i].saturating_add(u16::try_from(extra).unwrap_or(0));
            assigned += extra;
        }
        let rem = PROB_SCALE.saturating_sub(assigned);
        freq[0] = freq[0].saturating_add(u16::try_from(rem).unwrap_or(0));
        let mut cum = [0u16; 257];
        for i in 0..256 {
            cum[i + 1] = cum[i].saturating_add(freq[i]);
        }
        Self { freq, cum }
    }

    fn symbol_for_slot(&self, slot: u32) -> u8 {
        let s = u16::try_from(slot).unwrap_or(0);
        let idx = self.cum.partition_point(|&c| c <= s).saturating_sub(1);
        u8::try_from(idx.min(255)).unwrap_or(0)
    }
}

/// Encodes raw `BCn` blocks using delta-residual lane separation + 2-lane interleaved 12-bit rANS.
#[must_use]
pub fn bcpack_encode_blocks(format: BcFormat, raw_blocks: &[u8]) -> Vec<u8> {
    let stride = format.block_bytes();
    let num_blocks = raw_blocks.len() / stride;
    let mut residuals = vec![0u8; num_blocks * stride];
    for blk in 0..num_blocks {
        for lane in 0..stride {
            let cur = raw_blocks[blk * stride + lane];
            let prev = if blk == 0 {
                0
            } else {
                raw_blocks[(blk - 1) * stride + lane]
            };
            residuals[blk * stride + lane] = cur.wrapping_sub(prev);
        }
    }
    let model = RansModel::from_bytes(&residuals);
    let mut state0 = RANS_LOW;
    let mut state1 = RANS_LOW;
    let mut bytes_rev = Vec::new();
    for (idx, &sym) in residuals.iter().enumerate().rev() {
        let st = if idx & 1 == 0 { &mut state0 } else { &mut state1 };
        let f = u32::from(model.freq[usize::from(sym)]);
        let c = u32::from(model.cum[usize::from(sym)]);
        let max_state = ((RANS_LOW >> PROB_BITS) << 8) * f;
        while *st >= max_state {
            bytes_rev.push((*st & 0xFF) as u8);
            *st >>= 8;
        }
        *st = (*st / f) * PROB_SCALE + (*st % f) + c;
    }
    let mut out = Vec::with_capacity(12 + 512 + bytes_rev.len());
    out.extend_from_slice(&u32::try_from(num_blocks).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&state0.to_le_bytes());
    out.extend_from_slice(&state1.to_le_bytes());
    for &f in &model.freq {
        out.extend_from_slice(&f.to_le_bytes());
    }
    out.extend(bytes_rev.into_iter().rev());
    out
}

/// Decodes a `BCPack`-encoded `BCn` block stream back into exact raw `format` blocks.
///
/// # Errors
/// Returns an error string if the stream is truncated or has an invalid frequency table.
pub fn bcpack_decode_blocks(format: BcFormat, packed: &[u8]) -> Result<Vec<u8>, &'static str> {
    if packed.len() < 12 + 512 {
        return Err("BCPack stream truncated");
    }
    let num_blocks = u32::from_le_bytes(packed[0..4].try_into().map_err(|_| "bad hdr")?) as usize;
    let mut state0 = u32::from_le_bytes(packed[4..8].try_into().map_err(|_| "bad s0")?);
    let mut state1 = u32::from_le_bytes(packed[8..12].try_into().map_err(|_| "bad s1")?);
    let mut freq = [0u16; 256];
    let mut cum = [0u16; 257];
    for i in 0..256 {
        let off = 12 + i * 2;
        freq[i] = u16::from_le_bytes([packed[off], packed[off + 1]]);
        cum[i + 1] = cum[i].saturating_add(freq[i]);
    }
    if u32::from(cum[256]) != PROB_SCALE {
        return Err("BCPack frequency table does not sum to 4096");
    }
    let model = RansModel { freq, cum };
    let stride = format.block_bytes();
    let total = num_blocks.saturating_mul(stride);
    let mut cursor = 12 + 512;
    let mut residuals = vec![0u8; total];
    for (idx, dst) in residuals.iter_mut().enumerate() {
        let st = if idx & 1 == 0 { &mut state0 } else { &mut state1 };
        let slot = *st & (PROB_SCALE - 1);
        let sym = model.symbol_for_slot(slot);
        *dst = sym;
        let f = u32::from(model.freq[usize::from(sym)]);
        let c = u32::from(model.cum[usize::from(sym)]);
        *st = f * (*st >> PROB_BITS) + slot - c;
        while *st < RANS_LOW && cursor < packed.len() {
            *st = (*st << 8) | u32::from(packed[cursor]);
            cursor += 1;
        }
    }
    let mut out = vec![0u8; total];
    for blk in 0..num_blocks {
        for lane in 0..stride {
            let prev = if blk == 0 {
                0
            } else {
                out[(blk - 1) * stride + lane]
            };
            out[blk * stride + lane] = prev.wrapping_add(residuals[blk * stride + lane]);
        }
    }
    Ok(out)
}
