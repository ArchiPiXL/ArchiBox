//! Pure SPIR-V word encoding helpers.

use crate::op::Op;

pub(crate) const SPIRV_MAGIC: u32 = 0x0723_0203;
pub(crate) const SPIRV_VERSION_1_6: u32 = 0x0001_0600;
pub(crate) const ADDRESSING_LOGICAL: u32 = 0;
pub(crate) const MEMORY_MODEL_GLSL450: u32 = 1;
pub(crate) const EXEC_MODE_ORIGIN_UPPER_LEFT: u32 = 7;
pub(crate) const EXEC_MODE_LOCAL_SIZE: u32 = 17;

/// Appends a SPIR-V instruction (`(word_count << 16) | opcode` + operands).
pub(crate) fn push_inst(out: &mut Vec<u32>, op: Op, operands: &[u32]) {
    let word_count = u32::try_from(1 + operands.len()).unwrap_or(1);
    out.push((word_count << 16) + u32::from(op as u16));
    out.extend_from_slice(operands);
}

/// Encodes a NUL-terminated UTF-8 string into little-endian SPIR-V words.
pub(crate) fn encode_string(text: &str) -> Vec<u32> {
    let bytes = text.as_bytes();
    let total_bytes = bytes.len() + 1;
    let word_count = total_bytes.div_ceil(4);
    let mut words = vec![0u32; word_count];
    for (idx, &byte) in bytes.iter().enumerate() {
        words[idx / 4] |= u32::from(byte) << ((idx % 4) * 8);
    }
    words
}
