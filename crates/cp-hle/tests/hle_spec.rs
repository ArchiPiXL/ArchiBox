//! TDD specs for `cp-hle` (`VirtualFs`, `XMemArena`, `ThinCommandList`).

use cp_hle::{GpuCmd, ThinCommandList, VirtualFs, XMemArena};
use cp_mem::PAGE_SIZE;
use std::path::PathBuf;

#[test]
fn virtual_fs_maps_xbox_drives_and_blocks_path_traversal() {
    let vfs = VirtualFs::new(
        PathBuf::from("/games/title"),
        PathBuf::from("/tmp/cp"),
        PathBuf::from("/var/tmp/saves"),
    );
    assert_eq!(
        vfs.resolve(r"D:\common\shaders.sgd5"),
        Some(PathBuf::from("/games/title/common/shaders.sgd5"))
    );
    assert_eq!(
        vfs.resolve(r"u:\slot0\save.dat"),
        Some(PathBuf::from("/var/tmp/saves/slot0/save.dat"))
    );
    assert_eq!(vfs.resolve(r"D:\..\..\etc\passwd"), None);
    assert_eq!(vfs.resolve(r"Z:\unknown.bin"), None);
}

#[test]
fn xmem_arena_allocates_64k_aligned_and_coalesces_dirty_uploads() {
    let mut arena = XMemArena::new(PAGE_SIZE * 8);
    let r1 = arena.alloc(1000);
    let r2 = arena.alloc(PAGE_SIZE + 1);
    assert_eq!(r1, Some(0..PAGE_SIZE));
    assert_eq!(r2, Some(PAGE_SIZE..PAGE_SIZE * 3));

    arena.mark_written(0..256);
    arena.mark_written(PAGE_SIZE..PAGE_SIZE + 64);
    assert_eq!(arena.drain_uploads(), vec![0..PAGE_SIZE * 2]);
}

#[test]
fn thin_command_list_enforces_open_close_reset_lifecycle() {
    let mut list = ThinCommandList::new();
    assert!(list.record(GpuCmd::SetPipeline(42)));
    assert!(list.record(GpuCmd::DispatchMesh([16, 1, 1])));
    assert_eq!(list.close().len(), 2);
    // Recording after close must fail cleanly.
    assert!(!list.record(GpuCmd::Dispatch([1, 1, 1])));
    list.reset();
    assert!(list.record(GpuCmd::DrawInstanced(3, 1)));
    assert_eq!(list.close(), &[GpuCmd::DrawInstanced(3, 1)]);
}
