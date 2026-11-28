//! Real `DirectStorage` (`dstorage_xs.dll`) batched file-read and decompression queue (`HLE-04`).

use crate::vfs::VirtualFs;
use flate2::read::{DeflateDecoder, ZlibDecoder};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// Compression format of a `DirectStorage` asset payload on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DStorageCompression {
    /// Uncompressed raw byte range.
    None,
    /// RFC 1950 zlib-framed stream.
    Zlib,
    /// RFC 1951 raw deflate stream.
    Deflate,
}

/// Single queued `DirectStorage` file-read request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DStorageRequest {
    /// Xbox virtual path (e.g. `D:\data\pack.bin`).
    pub guest_path: String,
    /// Byte offset inside the source file.
    pub offset: u64,
    /// Number of compressed/raw bytes to read from disk.
    pub size: usize,
    /// Decompression codec applied after reading from disk.
    pub compression: DStorageCompression,
}

/// Batched `DirectStorage` I/O and decompression queue.
#[derive(Debug, Default)]
pub struct DStorageQueue {
    pending: Vec<DStorageRequest>,
    completed_batches: u64,
}

impl DStorageQueue {
    /// Creates an empty `DirectStorage` queue.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending: Vec::new(),
            completed_batches: 0,
        }
    }

    /// Enqueues a file-read request into the next submission batch.
    pub fn enqueue(&mut self, request: DStorageRequest) {
        self.pending.push(request);
    }

    /// Returns the number of queued, unsubmitted requests.
    #[must_use]
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// Returns the total number of batches successfully submitted.
    #[must_use]
    pub const fn completed_batches(&self) -> u64 {
        self.completed_batches
    }

    /// Executes all queued requests against `vfs` (case-insensitively on Linux) and returns
    /// each decompressed output buffer in submission order.
    ///
    /// # Errors
    /// Returns an error string if a path cannot be resolved, read, or decompressed.
    pub fn submit(&mut self, vfs: &VirtualFs) -> Result<Vec<Vec<u8>>, String> {
        let batch = std::mem::take(&mut self.pending);
        let mut results = Vec::with_capacity(batch.len());
        for req in batch {
            results.push(execute_request(vfs, &req)?);
        }
        self.completed_batches = self.completed_batches.saturating_add(1);
        Ok(results)
    }
}

fn execute_request(vfs: &VirtualFs, req: &DStorageRequest) -> Result<Vec<u8>, String> {
    let host_path = vfs
        .resolve_case_insensitive(&req.guest_path)
        .ok_or_else(|| format!("invalid guest path: {}", req.guest_path))?;
    let mut file = File::open(&host_path)
        .map_err(|e| format!("failed to open {}: {e}", host_path.display()))?;
    file.seek(SeekFrom::Start(req.offset))
        .map_err(|e| format!("seek failed at {}: {e}", req.offset))?;
    let mut raw = vec![0u8; req.size];
    file.read_exact(&mut raw)
        .map_err(|e| format!("read_exact({}) failed: {e}", req.size))?;
    decompress_payload(&raw, req.compression)
}

fn decompress_payload(raw: &[u8], codec: DStorageCompression) -> Result<Vec<u8>, String> {
    match codec {
        DStorageCompression::None => Ok(raw.to_vec()),
        DStorageCompression::Zlib => {
            let mut dec = ZlibDecoder::new(raw);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| format!("zlib decompress failed: {e}"))?;
            Ok(out)
        }
        DStorageCompression::Deflate => {
            let mut dec = DeflateDecoder::new(raw);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| format!("deflate decompress failed: {e}"))?;
            Ok(out)
        }
    }
}
