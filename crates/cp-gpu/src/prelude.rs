//! Submission-prelude texture upload queue with descriptor-slot readiness gating.
//!
//! Deduplicates repeated uploads targeting the same descriptor slot within a
//! frame and withholds slot visibility until the prelude copy batch completes,
//! preventing frame-order flicker and read-before-upload hazards.

use std::collections::{BTreeMap, BTreeSet};

/// Pending texture upload targeting a descriptor `slot` and guest address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureUpload {
    /// Descriptor table slot bound to this texture.
    pub slot: u32,
    /// Destination GPU/guest virtual address.
    pub dst_va: u64,
    /// Payload size in bytes.
    pub byte_len: u64,
    /// Monotonic generation counter for deduplication.
    pub generation: u64,
}

/// Pure prelude upload queue executed before the main graphics/compute pass.
#[derive(Debug, Clone, Default)]
pub struct UploadPrelude {
    pending: BTreeMap<u32, TextureUpload>,
    ready_slots: BTreeSet<u32>,
}

impl UploadPrelude {
    /// Creates an empty submission-prelude upload queue.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Enqueues a texture upload, keeping the newest generation per descriptor slot
    /// and gating the slot until [`Self::flush_prelude`] runs.
    pub fn enqueue(&mut self, upload: TextureUpload) {
        let replace = self
            .pending
            .get(&upload.slot)
            .is_none_or(|prev| upload.generation >= prev.generation);
        if replace {
            self.pending.insert(upload.slot, upload);
            self.ready_slots.remove(&upload.slot);
        }
    }

    /// Returns `true` only after the latest enqueued upload for `slot` has been flushed.
    #[must_use]
    pub fn is_slot_ready(&self, slot: u32) -> bool {
        self.ready_slots.contains(&slot)
    }

    /// Number of deduplicated uploads waiting for the next submission prelude.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Flushes all pending uploads in deterministic slot order and marks them ready.
    #[must_use]
    pub fn flush_prelude(&mut self) -> Vec<TextureUpload> {
        let batch: Vec<TextureUpload> = std::mem::take(&mut self.pending).into_values().collect();
        for item in &batch {
            self.ready_slots.insert(item.slot);
        }
        batch
    }
}
