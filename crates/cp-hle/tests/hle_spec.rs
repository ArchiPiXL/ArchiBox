//! TDD specs for `cp-hle` (`VirtualFs`, `XMemArena`, `ThinCommandList`).

use cp_hle::{GpuCmd, ThinCommandList, VirtualFs, XMEM_BASE_VA, XMemArena, plan_indirect_ordering};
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
    let t_path = vfs.resolve(r"T:\cache\./sub/a.bin");
    assert_eq!(
        t_path.as_deref().and_then(|p| p.to_str()),
        Some("/tmp/cp/cache/sub/a.bin")
    );
    assert_eq!(vfs.resolve(r"D:\..\..\etc\passwd"), None);
    assert_eq!(vfs.resolve(r"Z:\unknown.bin"), None);
}

#[test]
fn xmem_arena_allocates_64k_aligned_and_coalesces_dirty_uploads() {
    let mut arena = XMemArena::new(PAGE_SIZE * 4);
    let r1 = arena.alloc(1000);
    let r2 = arena.alloc(PAGE_SIZE + 1);
    assert_eq!(r1, Some(XMEM_BASE_VA..(XMEM_BASE_VA + PAGE_SIZE)));
    assert_eq!(
        r2,
        Some((XMEM_BASE_VA + PAGE_SIZE)..(XMEM_BASE_VA + PAGE_SIZE * 3))
    );
    // Exact remaining capacity succeeds; next alloc returns None.
    assert_eq!(
        arena.alloc(PAGE_SIZE),
        Some((XMEM_BASE_VA + PAGE_SIZE * 3)..(XMEM_BASE_VA + PAGE_SIZE * 4))
    );
    assert_eq!(arena.alloc(1), None);

    // Non-zero relative start verifies XMEM_BASE_VA + r.start offset math.
    arena.mark_written((XMEM_BASE_VA + PAGE_SIZE)..(XMEM_BASE_VA + PAGE_SIZE * 2 + 64));
    assert_eq!(
        arena.drain_uploads(),
        vec![(XMEM_BASE_VA + PAGE_SIZE)..(XMEM_BASE_VA + PAGE_SIZE * 3)]
    );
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

#[test]
fn plan_indirect_ordering_isolates_in_place_indirect_draws_after_compute() {
    let cmds = vec![
        GpuCmd::SetPipeline(1),
        GpuCmd::Dispatch([8, 1, 1]),
        GpuCmd::ExecuteIndirect {
            args_va: 0x1000,
            count_va: Some(0x1080),
            in_place: true,
        },
        GpuCmd::ExecuteIndirect {
            args_va: 0x2000,
            count_va: None,
            in_place: false,
        },
    ];
    let planned = plan_indirect_ordering(&cmds);
    assert_eq!(planned.len(), 5);
    assert_eq!(planned[2], GpuCmd::IndirectBarrier);
    assert!(matches!(
        planned[3],
        GpuCmd::ExecuteIndirect {
            args_va: 0x1000,
            in_place: true,
            ..
        }
    ));

    // No preceding compute -> no barrier inserted.
    let clean = vec![GpuCmd::ExecuteIndirect {
        args_va: 0x2000,
        count_va: None,
        in_place: true,
    }];
    assert_eq!(plan_indirect_ordering(&clean), clean);

    // Explicit barrier after compute prevents inserting a duplicate barrier.
    let explicit = vec![
        GpuCmd::Dispatch([1, 1, 1]),
        GpuCmd::IndirectBarrier,
        GpuCmd::ExecuteIndirect {
            args_va: 0x3000,
            count_va: None,
            in_place: true,
        },
    ];
    assert_eq!(plan_indirect_ordering(&explicit), explicit);
}
