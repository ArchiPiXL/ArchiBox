//! Live x86-64 ABI tests for `ThunkTable`, `Win64Teb`/`GsGuard`, and `clzero`.

#[cfg(target_arch = "x86_64")]
use cp_io::{
    ExecPage, GsGuard, IoToken, ThunkTable, Win64Peb, Win64Teb, decode_clzero_len,
    install_clzero_handler,
};

#[cfg(target_arch = "x86_64")]
extern "sysv64" fn test_dispatcher(id: u64, a0: u64, a1: u64, a2: u64, a3: u64) -> u64 {
    id * 1000 + a0 + a1 * 2 + a2 * 3 + a3 * 4
}

#[cfg(target_arch = "x86_64")]
#[test]
fn userspace_win64_thunk_forwards_id_and_all_four_args() -> Result<(), Box<dyn std::error::Error>> {
    let io = IoToken::root();
    let table = ThunkTable::build(&io, 4, test_dispatcher)?;
    assert_eq!(table.len(), 4);
    assert!(!table.is_empty());
    let slot2_va = table.slot_va(2).ok_or("missing slot 2")?;
    assert!(table.slot_va(4).is_none());

    // Build a Win64 caller in an ExecPage that calls `slot2_va(rcx, 10, 20, 30)`:
    //   sub rsp, 0x28               (32-byte shadow space + 8-byte alignment)
    //   mov edx, 10                 (a1 = 10)
    //   mov r8d, 20                 (a2 = 20)
    //   mov r9d, 30                 (a3 = 30)
    //   movabs rax, slot2_va
    //   call rax
    //   add rsp, 0x28
    //   ret
    let mut code = Vec::new();
    code.extend_from_slice(&[0x48, 0x83, 0xEC, 0x28]);
    code.extend_from_slice(&[0xBA, 10, 0, 0, 0]);
    code.extend_from_slice(&[0x41, 0xB8, 20, 0, 0, 0]);
    code.extend_from_slice(&[0x41, 0xB9, 30, 0, 0, 0]);
    code.extend_from_slice(&[0x48, 0xB8]);
    code.extend_from_slice(&slot2_va.to_le_bytes());
    code.extend_from_slice(&[0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x28, 0xC3]);

    let caller = ExecPage::from_code(&io, &code)?;
    let result = caller.call_win64_u64(&io, 7);
    // Expected: 2*1000 + 7 + 10*2 + 20*3 + 30*4 = 2000 + 7 + 20 + 60 + 120 = 2207
    assert_eq!(result, 2207);
    Ok(())
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn win64_teb_gs_segment_reads_self_and_peb_pointers() -> Result<(), Box<dyn std::error::Error>> {
    let io = IoToken::root();
    let peb = Win64Peb {
        image_base_address: 0x0001_4000_0000,
        ..Win64Peb::default()
    };
    let tls_slots = [0xCAFE_BABEu64];
    let mut teb = Win64Teb {
        thread_id: 77,
        last_error: 5,
        ..Win64Teb::default()
    };
    teb.bind_pointers(&peb, &tls_slots);

    // Win64 function reading `gs:[0x60]` (PEB pointer), then `[rax + 0x10]` (image_base_address):
    //   65 48 8B 04 25 60 00 00 00   mov rax, gs:[0x60]
    //   48 8B 40 10                  mov rax, [rax + 0x10]
    //   C3                           ret
    let code = [
        0x65, 0x48, 0x8B, 0x04, 0x25, 0x60, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x40, 0x10, 0xC3,
    ];
    let page = ExecPage::from_code(&io, &code)?;

    let _gs = GsGuard::install(&io, &teb)?;
    let observed_base = page.call_win64_u64(&io, 0);
    assert_eq!(observed_base, 0x0001_4000_0000);
    Ok(())
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[repr(align(64))]
struct AlignedLine([u8; 64]);

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn decodes_and_executes_clzero_cache_line_zeroing() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(decode_clzero_len(&[0x0F, 0x01, 0xFC]), Some(3));
    assert_eq!(decode_clzero_len(&[0x48, 0x0F, 0x01, 0xFC]), Some(4));
    assert_eq!(decode_clzero_len(&[0x67, 0x48, 0x0F, 0x01, 0xFC]), Some(5));
    assert_eq!(decode_clzero_len(&[0x90, 0x90, 0x90]), None);

    let io = IoToken::root();
    install_clzero_handler(&io)?;

    let mut line = AlignedLine([0xA5; 64]);

    // Win64 function: mov rax, rcx; clzero; mov eax, 1; ret
    let code = [0x48, 0x89, 0xC8, 0x0F, 0x01, 0xFC, 0xB8, 0x01, 0x00, 0x00, 0x00, 0xC3];
    let page = ExecPage::from_code(&io, &code)?;
    let rc = page.call_win64_u64(&io, line.0.as_mut_ptr() as usize as u64);
    assert_eq!(rc, 1);
    assert!(line.0.iter().all(|&b| b == 0));
    Ok(())
}
