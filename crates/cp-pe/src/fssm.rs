//! `FSSM` native GFX10 stage record parser.

use cp_core::bytes::{read_u32, read_u64, slice_at};
use cp_core::{ParseError, ParseResult};

const FSSM_VERSION: u32 = 0x101;
const FSSM_HEADER_SIZE: usize = 0x10;
const ABSENT_OFFSET: u64 = 0xDEAD_BEEF_DEAD_BEEF;
const RECORD_HEADER_SIZE: usize = 0x54;
const FLAG_WAVE32: u32 = 1 << 5;

const STAGE_SLOTS: [(HwStage, usize); 8] = [
    (HwStage::Ls, 0x08),
    (HwStage::Hs, 0x10),
    (HwStage::Es, 0x18),
    (HwStage::Gs, 0x20),
    (HwStage::Vs, 0x28),
    (HwStage::Ps, 0x30),
    (HwStage::Ms, 0x48),
    (HwStage::Cs, 0x60),
];

/// Hardware GFX10 shader stage slot inside an `FSSM` payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HwStage {
    /// Local shader (tessellation).
    Ls,
    /// Hull shader.
    Hs,
    /// Export shader.
    Es,
    /// Geometry shader.
    Gs,
    /// Vertex shader.
    Vs,
    /// Pixel shader.
    Ps,
    /// Mesh shader.
    Ms,
    /// Compute shader.
    Cs,
}

/// Decoded native GFX10 stage program extracted from `FSSM`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeProgram {
    /// Hardware stage slot.
    pub stage: HwStage,
    /// True if the program executes in Wave64 mode; false for Wave32.
    pub wave64: bool,
    /// Number of VGPRs declared by the program record.
    pub vgprs: u16,
    /// Number of SGPRs declared by the program record.
    pub sgprs: u16,
    /// Local data share (LDS) byte size declared at record `+0x4c`.
    pub lds_bytes: u32,
    /// Root layout parameter count.
    pub root_param_count: u32,
    /// Used-resource descriptor count.
    pub used_resource_count: u32,
    /// Raw GFX10 (RDNA 2) machine-code bytes.
    pub code: Vec<u8>,
}

/// Parses all present stage programs from an unpacked `FSSM` blob.
///
/// # Errors
/// Returns [`ParseError`] if magic, version, or stage record bounds are invalid.
pub fn parse_fssm(blob: &[u8]) -> ParseResult<Vec<NativeProgram>> {
    if blob.get(0..4) != Some(b"FSSM") {
        return Err(ParseError::BadMagic { expected: "FSSM" });
    }
    let version = read_u32(blob, 4)?;
    if version != FSSM_VERSION {
        return Err(ParseError::Malformed("unsupported FSSM version"));
    }
    let payload_len = usize::try_from(read_u64(blob, 8)?)
        .map_err(|_| ParseError::Malformed("FSSM payload size overflow"))?;
    let payload = slice_at(blob, FSSM_HEADER_SIZE, payload_len)?;
    let mut programs = Vec::new();
    for (stage, slot_offset) in STAGE_SLOTS {
        let record_offset = read_u64(payload, slot_offset)?;
        if record_offset != ABSENT_OFFSET {
            programs.push(parse_stage_record(payload, stage, record_offset)?);
        }
    }
    Ok(programs)
}

fn parse_stage_record(
    payload: &[u8],
    stage: HwStage,
    record_offset_u64: u64,
) -> ParseResult<NativeProgram> {
    let record_offset = usize::try_from(record_offset_u64)
        .map_err(|_| ParseError::Malformed("stage record offset overflow"))?;
    let record = slice_at(payload, record_offset, RECORD_HEADER_SIZE)?;
    let code_offset = usize::try_from(read_u64(record, 0x00)?)
        .map_err(|_| ParseError::Malformed("code offset overflow"))?;
    let code_size = usize::try_from(read_u64(record, 0x08)?)
        .map_err(|_| ParseError::Malformed("code size overflow"))?;
    let flags = read_u32(record, 0x14)?;
    let root_param_count = read_u32(record, 0x38)?;
    let used_resource_count = read_u32(record, 0x3C)?;
    let lds_bytes = read_u32(record, 0x4C)?;
    let regs = read_u32(record, 0x50)?;
    let code = slice_at(payload, code_offset, code_size)?.to_vec();
    Ok(NativeProgram {
        stage,
        wave64: (flags & FLAG_WAVE32) == 0,
        vgprs: (regs & 0x3FF) as u16,
        sgprs: ((regs >> 20) & 0xFF) as u16,
        lds_bytes,
        root_param_count,
        used_resource_count,
        code,
    })
}
