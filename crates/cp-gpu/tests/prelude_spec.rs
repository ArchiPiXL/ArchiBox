//! TDD specs for submission-prelude texture upload gating (`cp_gpu::prelude`).

use cp_gpu::prelude::{TextureUpload, UploadPrelude};

#[test]
fn prelude_deduplicates_by_slot_and_gates_readiness_until_flush() {
    let mut prelude = UploadPrelude::new();
    prelude.enqueue(TextureUpload {
        slot: 10,
        dst_va: 0x1000,
        byte_len: 4096,
        generation: 1,
    });
    // Newer upload for same slot replaces older generation.
    prelude.enqueue(TextureUpload {
        slot: 10,
        dst_va: 0x2000,
        byte_len: 8192,
        generation: 2,
    });
    // Stale generation is ignored.
    prelude.enqueue(TextureUpload {
        slot: 10,
        dst_va: 0x3000,
        byte_len: 1024,
        generation: 1,
    });
    prelude.enqueue(TextureUpload {
        slot: 3,
        dst_va: 0x4000,
        byte_len: 65_536,
        generation: 1,
    });

    assert_eq!(prelude.pending_count(), 2);
    assert!(!prelude.is_slot_ready(3));
    assert!(!prelude.is_slot_ready(10));

    let batch = prelude.flush_prelude();
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].slot, 3);
    assert_eq!(batch[1].slot, 10);
    assert_eq!(batch[1].dst_va, 0x2000);
    assert!(prelude.is_slot_ready(3));
    assert!(prelude.is_slot_ready(10));
    assert_eq!(prelude.pending_count(), 0);
}
