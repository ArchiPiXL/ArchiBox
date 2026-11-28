//! Tests for case-insensitive Linux VFS lookup and `DirectStorage` batched I/O + decompression.

use cp_hle::{DStorageCompression, DStorageQueue, DStorageRequest, VirtualFs};
use flate2::Compression;
use flate2::write::{DeflateEncoder, ZlibEncoder};
use std::io::Write;
use std::path::PathBuf;

fn unique_test_dir(name: &str) -> Result<PathBuf, std::io::Error> {
    let dir = std::env::temp_dir().join(format!("cp_hle_{name}_{}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(dir)
}

#[test]
fn resolves_mixed_case_xbox_paths_on_linux_disk() -> Result<(), Box<dyn std::error::Error>> {
    let root = unique_test_dir("case_vfs")?;
    let nested = root.join("data").join("shaders");
    std::fs::create_dir_all(&nested)?;
    let real_file = nested.join("main.bin");
    std::fs::write(&real_file, b"GFX10_BLOB")?;

    let vfs = VirtualFs::new(root.clone(), root.clone(), root.clone());
    let found = vfs
        .resolve_case_insensitive(r"D:\DATA\Shaders\MAIN.BIN")
        .ok_or("failed to resolve")?;
    assert_eq!(found, real_file);
    assert!(vfs.resolve_case_insensitive(r"D:\..\etc\passwd").is_none());

    std::fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn dstorage_queue_reads_raw_zlib_and_deflate_batches() -> Result<(), Box<dyn std::error::Error>> {
    let root = unique_test_dir("dstorage")?;
    std::fs::create_dir_all(root.join("assets"))?;
    let payload = b"Xbox Series X DirectStorage streaming payload 1234567890!";

    // Write raw file with 8-byte header prefix
    let mut raw_file = vec![0xAA; 8];
    raw_file.extend_from_slice(payload);
    std::fs::write(root.join("assets/raw.bin"), &raw_file)?;

    // Write zlib-compressed file
    let mut z_enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    z_enc.write_all(payload)?;
    let z_bytes = z_enc.finish()?;
    std::fs::write(root.join("assets/packed.z"), &z_bytes)?;

    // Write raw-deflate file
    let mut d_enc = DeflateEncoder::new(Vec::new(), Compression::fast());
    d_enc.write_all(payload)?;
    let d_bytes = d_enc.finish()?;
    std::fs::write(root.join("assets/packed.df"), &d_bytes)?;

    let vfs = VirtualFs::new(root.clone(), root.clone(), root.clone());
    let mut queue = DStorageQueue::new();
    queue.enqueue(DStorageRequest {
        guest_path: r"D:\ASSETS\RAW.BIN".to_owned(),
        offset: 8,
        size: payload.len(),
        compression: DStorageCompression::None,
    });
    queue.enqueue(DStorageRequest {
        guest_path: r"D:\Assets\PACKED.Z".to_owned(),
        offset: 0,
        size: z_bytes.len(),
        compression: DStorageCompression::Zlib,
    });
    queue.enqueue(DStorageRequest {
        guest_path: r"D:\assets\PACKED.DF".to_owned(),
        offset: 0,
        size: d_bytes.len(),
        compression: DStorageCompression::Deflate,
    });
    assert_eq!(queue.pending_len(), 3);

    let out = queue.submit(&vfs)?;
    assert_eq!(queue.pending_len(), 0);
    assert_eq!(queue.completed_batches(), 1);
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].as_slice(), payload);
    assert_eq!(out[1].as_slice(), payload);
    assert_eq!(out[2].as_slice(), payload);

    std::fs::remove_dir_all(&root)?;
    Ok(())
}
