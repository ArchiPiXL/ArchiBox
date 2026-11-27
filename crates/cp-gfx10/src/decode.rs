//! CFG-following GFX10 program decoder.

use crate::encoding::{classify, word_at};
use crate::flow::{ControlFlow, next_flow};
use crate::{DecodeError, Instruction, MAX_WORDS, WordBuf};
use std::collections::BTreeMap;

/// Decodes every GFX10 instruction reachable from offset 0, sorted by offset.
///
/// # Errors
/// Returns [`DecodeError`] on unaligned input, invalid encodings, truncated
/// words, out-of-bounds branches, or overlapping jump targets.
pub fn decode_program(code: &[u8]) -> Result<Vec<Instruction>, DecodeError> {
    if !code.len().is_multiple_of(4) {
        return Err(DecodeError {
            offset: code.len(),
            reason: "code size is not a multiple of 4",
        });
    }
    if code.is_empty() {
        return Ok(Vec::new());
    }
    let mut decoded: BTreeMap<usize, Instruction> = BTreeMap::new();
    let mut worklist = vec![0usize];
    while let Some(entry) = worklist.pop() {
        decode_chain(code, entry, &mut decoded, &mut worklist)?;
    }
    let instructions: Vec<Instruction> = decoded.into_values().collect();
    verify_no_overlap(&instructions)?;
    Ok(instructions)
}

fn decode_chain(
    code: &[u8],
    start: usize,
    decoded: &mut BTreeMap<usize, Instruction>,
    worklist: &mut Vec<usize>,
) -> Result<(), DecodeError> {
    let mut offset = start;
    while !decoded.contains_key(&offset) {
        let inst = decode_one(code, offset)?;
        let next = offset + inst.byte_len();
        let flow = next_flow(&inst, code.len(), |at| {
            decoded.range(..at).next_back().map(|(_, prev)| prev)
        })?;
        decoded.insert(offset, inst);
        match flow {
            ControlFlow::Next => offset = next,
            ControlFlow::Stop => break,
            ControlFlow::Jump(target) => offset = target,
            ControlFlow::Branch(target) => {
                worklist.push(target);
                offset = next;
            }
        }
    }
    Ok(())
}

fn decode_one(code: &[u8], offset: usize) -> Result<Instruction, DecodeError> {
    let hdr = classify(code, offset)?;
    let mut words = [0u32; MAX_WORDS];
    for (index, slot) in words.iter_mut().take(usize::from(hdr.word_count)).enumerate() {
        *slot = word_at(code, offset, index)?;
    }
    Ok(Instruction::new(
        offset,
        hdr.encoding,
        hdr.opcode,
        WordBuf::new(words, hdr.word_count),
    ))
}

fn verify_no_overlap(instructions: &[Instruction]) -> Result<(), DecodeError> {
    for pair in instructions.windows(2) {
        if pair[0].offset + pair[0].byte_len() > pair[1].offset {
            return Err(DecodeError {
                offset: pair[1].offset,
                reason: "branch target lands inside another instruction",
            });
        }
    }
    Ok(())
}
