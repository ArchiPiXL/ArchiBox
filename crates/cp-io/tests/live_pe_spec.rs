//! Live OS-mapped PE64 execution test: maps `.text` (RX), `.rdata` (R), `.data` (RW),
//! applies DIR64 relocation against the real OS base VA, enforces W^X `mprotect`,
//! and runs the guest Win64 x86-64 entry point natively on the CPU.

use cp_io::{IoToken, LiveImage};
use cp_pe::Pe64Image;

const IMAGE_BASE: u64 = 0x0001_4000_0000;
const OPT_OFF: usize = 0x98;

fn write_u16(buf: &mut [u8], off: usize, val: u16) {
    buf[off..off + 2].copy_from_slice(&val.to_le_bytes());
}

fn write_u32(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

fn write_u64(buf: &mut [u8], off: usize, val: u64) {
    buf[off..off + 8].copy_from_slice(&val.to_le_bytes());
}

fn write_section(buf: &mut [u8], off: usize, name: &[u8], rva: u32, raw_off: u32, chars: u32) {
    buf[off..off + name.len()].copy_from_slice(name);
    write_u32(buf, off + 8, 0x1000);
    write_u32(buf, off + 12, rva);
    write_u32(buf, off + 16, 0x1000);
    write_u32(buf, off + 20, raw_off);
    write_u32(buf, off + 36, chars);
}

fn build_executable_pe64() -> Vec<u8> {
    let mut pe = vec![0u8; 0x4000];
    write_u16(&mut pe, 0, 0x5A4D);
    write_u32(&mut pe, 0x3C, 0x80);
    write_u32(&mut pe, 0x80, 0x0000_4550);
    write_u16(&mut pe, 0x84, 0x8664);
    write_u16(&mut pe, 0x86, 3);
    write_u16(&mut pe, 0x94, 0xF0);
    write_u16(&mut pe, OPT_OFF, 0x020B);
    write_u32(&mut pe, OPT_OFF + 16, 0x1000); // entry_point_rva
    write_u64(&mut pe, OPT_OFF + 24, IMAGE_BASE);
    write_u32(&mut pe, OPT_OFF + 108, 16);
    // Data Directory 5 (Base Relocations) at `.rdata` RVA 0x2000, size 12
    write_u32(&mut pe, OPT_OFF + 112 + 5 * 8, 0x2000);
    write_u32(&mut pe, OPT_OFF + 112 + 5 * 8 + 4, 12);

    let sec = OPT_OFF + 0xF0;
    write_section(&mut pe, sec, b".text", 0x1000, 0x1000, 0x6000_0020);
    write_section(&mut pe, sec + 40, b".rdata", 0x2000, 0x2000, 0x4000_0040);
    write_section(&mut pe, sec + 80, b".data", 0x3000, 0x3000, 0xC000_0040);

    // `.text` at raw 0x1000 (RVA 0x1000):
    //   48 BA <u64 imm>   mov rdx, IMAGE_BASE + 0x3000  (DIR64 relocated at offset +2!)
    //   48 8B 02          mov rax, [rdx]
    //   48 01 C8          add rax, rcx
    //   48 89 02          mov [rdx], rax
    //   C3                ret
    pe[0x1000] = 0x48;
    pe[0x1001] = 0xBA;
    write_u64(&mut pe, 0x1002, IMAGE_BASE + 0x3000);
    pe[0x100A..0x1014].copy_from_slice(&[0x48, 0x8B, 0x02, 0x48, 0x01, 0xC8, 0x48, 0x89, 0x02, 0xC3]);

    // `.rdata` at raw 0x2000 (RVA 0x2000): Base Relocation block for RVA 0x1002 (DIR64)
    write_u32(&mut pe, 0x2000, 0x1000);
    write_u32(&mut pe, 0x2004, 12);
    write_u16(&mut pe, 0x2008, (10 << 12) | 0x002);

    // `.data` at raw 0x3000 (RVA 0x3000): initial counter = 0x1000
    write_u64(&mut pe, 0x3000, 0x1000);
    pe
}

#[cfg(target_arch = "x86_64")]
#[test]
fn maps_relocates_protects_and_executes_live_pe64_on_cpu() -> Result<(), Box<dyn std::error::Error>> {
    let io = IoToken::root();
    let raw = build_executable_pe64();
    let pe = Pe64Image::parse(&raw)?;

    let mut live = LiveImage::map_rw(&io, &raw, &pe)?;
    assert_eq!(live.relocs_applied(), 1);
    assert_ne!(live.base_va(), 0);
    live.protect_sections(&pe)?;

    let out = live.call_entry_win64_u64(&io, 42)?;
    assert_eq!(out, 0x102A);
    assert_eq!(live.read_u64(0x3000), Some(0x102A));
    Ok(())
}
