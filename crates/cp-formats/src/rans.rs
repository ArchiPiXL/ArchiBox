//! Pure-Rust 12-bit rANS entropy codec (`BCPack` BC1-BC7 stream compression core).

const PROB_BITS: u32 = 12;
const PROB_SCALE: u32 = 1 << PROB_BITS;
const PROB_MASK: u32 = PROB_SCALE - 1;
const RANS_L: u32 = 1 << 23;

/// Per-symbol cumulative frequency entry for 12-bit rANS decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RansSymbol {
    start: u16,
    freq: u16,
}

/// Normalized 12-bit rANS probability model (up to 256 byte symbols).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RansTable {
    symbols: [RansSymbol; 256],
    slot_to_sym: Vec<u8>,
}

impl RansTable {
    /// Builds a normalized 12-bit rANS table from raw symbol counts.
    ///
    /// # Errors
    /// Returns an error if all counts are zero.
    pub fn from_counts(counts: &[u32; 256]) -> Result<Self, &'static str> {
        let total: u64 = counts.iter().map(|&c| u64::from(c)).sum();
        if total == 0 {
            return Err("rANS counts must have at least one non-zero entry");
        }
        let freqs = normalize_counts(counts, total);
        let mut symbols = [RansSymbol { start: 0, freq: 0 }; 256];
        let mut slot_to_sym = vec![0u8; PROB_SCALE as usize];
        let mut cum = 0u16;
        for (sym, &freq) in freqs.iter().enumerate() {
            symbols[sym] = RansSymbol { start: cum, freq };
            let sym_u8 = u8::try_from(sym).unwrap_or(0);
            slot_to_sym[usize::from(cum)..usize::from(cum + freq)].fill(sym_u8);
            cum += freq;
        }
        Ok(Self {
            symbols,
            slot_to_sym,
        })
    }

    const fn symbol(&self, sym: u8) -> RansSymbol {
        self.symbols[sym as usize]
    }
}

fn normalize_counts(counts: &[u32; 256], total: u64) -> [u16; 256] {
    let mut freqs = [0u16; 256];
    let mut sum = 0u32;
    let mut max_idx = 0usize;
    for (idx, &c) in counts.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let scaled = ((u64::from(c) * u64::from(PROB_SCALE)) / total).max(1);
        let freq = u16::try_from(scaled).unwrap_or(1);
        freqs[idx] = freq;
        sum += u32::from(freq);
        if freqs[idx] > freqs[max_idx] {
            max_idx = idx;
        }
    }
    adjust_scale(&mut freqs, sum, max_idx);
    freqs
}

fn adjust_scale(freqs: &mut [u16; 256], mut sum: u32, max_idx: usize) {
    while sum < PROB_SCALE {
        freqs[max_idx] += 1;
        sum += 1;
    }
    while sum > PROB_SCALE {
        if let Some(slot) = freqs.iter_mut().find(|f| **f > 1) {
            *slot -= 1;
            sum -= 1;
        } else {
            break;
        }
    }
}

/// Encodes `input` bytes using 32-bit rANS into a compressed byte stream.
#[must_use]
pub fn rans_encode(table: &RansTable, input: &[u8]) -> Vec<u8> {
    let mut state = RANS_L;
    let mut rev_bytes = Vec::with_capacity(input.len() + 4);
    for &sym in input.iter().rev() {
        let entry = table.symbol(sym);
        let freq = u32::from(entry.freq);
        let max_state = ((RANS_L >> PROB_BITS) << 8) * freq;
        while state >= max_state {
            rev_bytes.push((state & 0xFF) as u8);
            state >>= 8;
        }
        state = ((state / freq) << PROB_BITS) + (state % freq) + u32::from(entry.start);
    }
    let mut out = Vec::with_capacity(4 + rev_bytes.len());
    out.extend_from_slice(&state.to_le_bytes());
    out.extend(rev_bytes.into_iter().rev());
    out
}

/// Decodes `output_len` bytes from a 32-bit rANS compressed stream.
///
/// # Errors
/// Returns an error if the compressed stream is truncated or malformed.
pub fn rans_decode(
    table: &RansTable,
    encoded: &[u8],
    output_len: usize,
) -> Result<Vec<u8>, &'static str> {
    if encoded.len() < 4 {
        return Err("rANS stream shorter than 4-byte initial state");
    }
    let mut state = u32::from_le_bytes([encoded[0], encoded[1], encoded[2], encoded[3]]);
    let mut cursor = 4usize;
    let mut out = Vec::with_capacity(output_len);
    for _ in 0..output_len {
        let slot = (state & PROB_MASK) as usize;
        let sym = table.slot_to_sym[slot];
        out.push(sym);
        let entry = table.symbol(sym);
        state = u32::from(entry.freq) * (state >> PROB_BITS) + (state & PROB_MASK)
            - u32::from(entry.start);
        while state < RANS_L {
            let Some(&byte) = encoded.get(cursor) else {
                return Err("rANS stream truncated during renormalization");
            };
            state = (state << 8) | u32::from(byte);
            cursor += 1;
        }
    }
    Ok(out)
}
