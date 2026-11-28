//! End-to-end Milestone 1 live CPU execution test:
//! Maps a real PE64 binary importing `xmem.dll!XMemAlloc` and `xmem.dll!XMemFree` into real OS
//! pages (`LiveImage`), patches its IAT with real userspace `ThunkTable` stubs backed by
//! `VirtualHeap` (real OS `mmap`/`munmap`), enforces W^X `mprotect`, and executes the guest
//! x86-64 PE64 entry point natively on the CPU!

#[cfg(target_arch = "x86_64")]
use cp_io::{IoToken, LiveImage, ThunkTable, VirtualHeap};
#[cfg(target_arch = "x86_64")]
use cp_pe::Pe64Image;
#[cfg(target_arch = "x86_64")]
use std::sync::Mutex;

#[cfg(target_arch = "x86_64")]
static TEST_HEAP: Mutex<Option<VirtualHeap>> = Mutex::new(None);

#[cfg(target_arch = "x86_64")]
extern "sysv64" fn live_xmem_dispatch(id: u64, a0: u64, _a1: u64, _a2: u64, _a3: u64) -> u64 {
    let io = IoToken::root();
    let Ok(mut guard) = TEST_HEAP.lock() else {
        return 0;
    };
    let heap = guard.get_or_insert_with(VirtualHeap::new);
    match id {
        0 => heap.alloc(&io, a0).unwrap_or(0),
        1 => u64::from(heap.free(&io, a0)),
        _ => 0,
    }
}

#[cfg(target_arch = "x86_64")]
fn write_u16(buf: &mut [u8], off: usize, val: u16) {
    buf[off..off + 2].copy_from_slice(&val.to_le_bytes());
}

#[cfg(target_arch = "x86_64")]
fn write_u32(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

#[cfg(target_arch = "x86_64")]
fn write_u64(buf: &mut [u8], off: usize, val: u64) {
    buf[off..off + 8].copy_from_slice(&val.to_le_bytes());
}

#[cfg(target_arch = "x86_64")]
fn build_guest_pe64_with_xmem_iat() -> Vec<u8> {
    const OPT_OFF: usize = 0x98;
    let mut pe = vec![0u8; 0x3000];
    write_u16(&mut pe, 0, 0x5A4D);
    write_u32(&mut pe, 0x3C, 0x80);
    write_u32(&mut pe, 0x80, 0x0000_4550);
    write_u16(&mut pe, 0x84, 0x8664);
    write_u16(&mut pe, 0x86, 2);
    write_u16(&mut pe, 0x94, 0xF0);
    write_u16(&mut pe, OPT_OFF, 0x020B);
    write_u32(&mut pe, OPT_OFF + 16, 0x1000);
    write_u64(&mut pe, OPT_OFF + 24, 0x0001_4000_0000);
    write_u32(&mut pe, OPT_OFF + 108, 16);
    // Data Directory 1 (Imports) at `.rdata` RVA 0x2000
    write_u32(&mut pe, OPT_OFF + 112 + 8, 0x2000);
    write_u32(&mut pe, OPT_OFF + 112 + 12, 40);

    // Section 0: `.text` (RVA 0x1000, raw 0x1000, RX)
    let s0 = OPT_OFF + 0xF0;
    pe[s0..s0 + 5].copy_from_slice(b".text");
    write_u32(&mut pe, s0 + 8, 0x1000);
    write_u32(&mut pe, s0 + 12, 0x1000);
    write_u32(&mut pe, s0 + 16, 0x1000);
    write_u32(&mut pe, s0 + 20, 0x1000);
    write_u32(&mut pe, s0 + 36, 0x6000_0020);

    // Section 1: `.rdata` (RVA 0x2000, raw 0x2000, R)
    let s1 = s0 + 40;
    pe[s1..s1 + 6].copy_from_slice(b".rdata");
    write_u32(&mut pe, s1 + 8, 0x1000);
    write_u32(&mut pe, s1 + 12, 0x2000);
    write_u32(&mut pe, s1 + 16, 0x1000);
    write_u32(&mut pe, s1 + 20, 0x2000);
    write_u32(&mut pe, s1 + 36, 0x4000_0040);

    // Import Descriptor at raw 0x2000 (RVA 0x2000):
    //   OriginalFirstThunk = 0x2040, Name = 0x2080, FirstThunk (IAT) = 0x2060
    write_u32(&mut pe, 0x2000, 0x2040);
    write_u32(&mut pe, 0x200C, 0x2080);
    write_u32(&mut pe, 0x2010, 0x2060);
    // Thunk list at 0x2040: [0x2090 ("XMemAlloc"), 0x20A0 ("XMemFree"), 0]
    write_u64(&mut pe, 0x2040, 0x2090);
    write_u64(&mut pe, 0x2048, 0x20A0);
    pe[0x2080..0x2089].copy_from_slice(b"xmem.dll\0");
    pe[0x2092..0x209C].copy_from_slice(b"XMemAlloc\0");
    pe[0x20A2..0x20AB].copy_from_slice(b"XMemFree\0");

    // Guest `.text` at RVA 0x1000 (Win64 ABI: arg0 in rcx = value to add):
    //   push rbx; push r12; sub rsp, 0x28          (4 + 4? 1+2+4 = 7 bytes; rsp%16==0!)
    //   mov r12, rcx                               (3 bytes: 49 89 CC) -> save arg0
    //   mov ecx, 4096                              (5 bytes: B9 00 10 00 00)
    //   call qword ptr [rip + disp_to_0x2060]      (6 bytes: FF 15 <disp32>) -> XMemAlloc
    //   mov rbx, rax                               (3 bytes: 48 89 C3) -> ptr
    //   movabs rax, 0xDEAD_BEEF_CAFE_0001          (10 bytes: 48 B8 <imm64>)
    //   mov [rbx], rax                             (3 bytes: 48 89 03)
    //   add [rbx], r12                             (3 bytes: 4C 01 23)
    //   mov r12, [rbx]                             (3 bytes: 4C 8B 23) -> read back!
    //   mov rcx, rbx                               (3 bytes: 48 89 D9)
    //   call qword ptr [rip + disp_to_0x2068]      (6 bytes: FF 15 <disp32>) -> XMemFree
    //   mov rax, r12                               (3 bytes: 4C 89 E0)
    //   add rsp, 0x28; pop r12; pop rbx; ret       (8 bytes: 48 83 C4 28 41 5C 5B C3)
    let mut code = Vec::new();
    code.extend_from_slice(&[0x53, 0x41, 0x54, 0x48, 0x83, 0xEC, 0x28]);
    code.extend_from_slice(&[0x49, 0x89, 0xCC]);
    code.extend_from_slice(&[0xB9, 0x00, 0x10, 0x00, 0x00]);
    let alloc_next_rva = 0x1000i32 + i32::try_from(code.len() + 6).unwrap_or(0);
    let alloc_disp = 0x2060i32 - alloc_next_rva;
    code.extend_from_slice(&[0xFF, 0x15]);
    code.extend_from_slice(&alloc_disp.to_le_bytes());
    code.extend_from_slice(&[0x48, 0x89, 0xC3]);
    code.extend_from_slice(&[0x48, 0xB8]);
    code.extend_from_slice(&0xDEAD_BEEF_CAFE_0001u64.to_le_bytes());
    code.extend_from_slice(&[0x48, 0x89, 0x03, 0x4C, 0x01, 0x23, 0x4C, 0x8B, 0x23]);
    code.extend_from_slice(&[0x48, 0x89, 0xD9]);
    let free_next_rva = 0x1000i32 + i32::try_from(code.len() + 6).unwrap_or(0);
    let free_disp = 0x2068i32 - free_next_rva;
    code.extend_from_slice(&[0xFF, 0x15]);
    code.extend_from_slice(&free_disp.to_le_bytes());
    code.extend_from_slice(&[0x4C, 0x89, 0xE0, 0x48, 0x83, 0xC4, 0x28, 0x41, 0x5C, 0x5B, 0xC3]);

    pe[0x1000..0x1000 + code.len()].copy_from_slice(&code);
    pe
}

#[cfg(target_arch = "x86_64")]
#[test]
fn guest_pe64_calls_xmem_alloc_writes_real_os_ram_and_frees_via_iat_thunks()
-> Result<(), Box<dyn std::error::Error>> {
    let io = IoToken::root();
    let raw = build_guest_pe64_with_xmem_iat();
    let pe = Pe64Image::parse(&raw)?;
    let thunks = ThunkTable::build(&io, 2, live_xmem_dispatch)?;

    let mut image = LiveImage::map_rw(&io, &raw, &pe)?;
    let patched = image.patch_iat(&pe, |dll, sym| match (dll, sym) {
        ("xmem.dll", "XMemAlloc") => thunks.slot_va(0).unwrap_or(0),
        ("xmem.dll", "XMemFree") => thunks.slot_va(1).unwrap_or(0),
        _ => 0,
    });
    assert_eq!(patched, 2);
    image.protect_sections(&pe)?;

    let result = image.call_entry_win64_u64(&io, 41)?;
    assert_eq!(result, 0xDEAD_BEEF_CAFE_002A);

    let guard = TEST_HEAP.lock().map_err(|_| "mutex poisoned")?;
    let heap = guard.as_ref().ok_or("heap not initialized")?;
    assert_eq!(heap.live_allocations(), 0);
    assert_eq!(heap.live_bytes(), 0);
    Ok(())
}
