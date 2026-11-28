//! Integration specs for the isolated `cp-io` W^X execution boundary.

use cp_io::{ExecPage, IoError, IoToken};
use std::fs;

fn count_anon_rx_maps() -> usize {
    fs::read_to_string("/proc/self/maps")
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains(" r-xp 00000000 00:00 0"))
        .count()
}

#[test]
fn rejects_empty_code_buffer_and_formats_errors() {
    let io = IoToken::root();
    assert_eq!(ExecPage::from_code(&io, &[]).err(), Some(IoError::EmptyCode));
    assert!(IoError::EmptyCode.to_string().contains("empty"));
    assert!(IoError::SizeOverflow.to_string().contains("overflow"));
    assert!(IoError::MmapFailed.to_string().contains("mmap"));
    assert!(IoError::MprotectFailed.to_string().contains("mprotect"));
}

#[cfg(target_arch = "x86_64")]
#[test]
fn executes_real_win64_x86_64_machine_code_in_wx_page_and_unmaps_on_drop() -> Result<(), IoError> {
    let io = IoToken::root();
    let before = count_anon_rx_maps();
    // Win64 ABI: arg0 arrives in RCX, return value in RAX.
    //   48 89 C8        mov rax, rcx
    //   48 83 C0 2A     add rax, 42
    //   C3              ret
    let code: [u8; 8] = [0x48, 0x89, 0xC8, 0x48, 0x83, 0xC0, 0x2A, 0xC3];
    {
        let page = ExecPage::from_code(&io, &code)?;
        assert_eq!(page.code_len(), 8);
        assert_eq!(page.mapped_len(), 4096);
        assert!(count_anon_rx_maps() > before);
        assert_eq!(page.call_win64_u64(&io, 100), 142);
        assert_eq!(page.call_win64_u64(&io, 0), 42);
    }
    assert_eq!(count_anon_rx_maps(), before);
    Ok(())
}
