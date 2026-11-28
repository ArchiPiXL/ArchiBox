//! End-to-end CLI integration tests exercising every `clean-port` subcommand.

use flate2::Compression;
use flate2::write::{DeflateEncoder, ZlibEncoder};
use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let path = env::temp_dir().join(format!("cp-cli-{}-{name}", std::process::id()));
        fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(Self(path))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn run_cli(args: &[&str]) -> Result<(bool, String, String), String> {
    let out = Command::new(env!("CARGO_BIN_EXE_clean-port"))
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

fn build_synthetic_pe64() -> Vec<u8> {
    let mut img = vec![0u8; 0x600];
    img[0..2].copy_from_slice(&0x5A4D_u16.to_le_bytes());
    img[0x3C..0x40].copy_from_slice(&0x80_u32.to_le_bytes());
    img[0x80..0x84].copy_from_slice(&0x0000_4550_u32.to_le_bytes());
    img[0x84..0x86].copy_from_slice(&0x8664_u16.to_le_bytes());
    img[0x86..0x88].copy_from_slice(&2_u16.to_le_bytes());
    img[0x94..0x96].copy_from_slice(&0x90_u16.to_le_bytes());
    img[0x98..0x9A].copy_from_slice(&0x020B_u16.to_le_bytes());
    img[0xA8..0xAC].copy_from_slice(&0x1000_u32.to_le_bytes());
    img[0xB0..0xB8].copy_from_slice(&0x0001_4000_0000_u64.to_le_bytes());
    img[0x104..0x108].copy_from_slice(&2_u32.to_le_bytes());
    img[0x110..0x114].copy_from_slice(&0x2000_u32.to_le_bytes());
    img[0x128..0x12D].copy_from_slice(b".text");
    img[0x130..0x134].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x134..0x138].copy_from_slice(&0x1000_u32.to_le_bytes());
    img[0x138..0x13C].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x13C..0x140].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x150..0x156].copy_from_slice(b".idata");
    img[0x158..0x15C].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x15C..0x160].copy_from_slice(&0x2000_u32.to_le_bytes());
    img[0x160..0x164].copy_from_slice(&0x200_u32.to_le_bytes());
    img[0x164..0x168].copy_from_slice(&0x400_u32.to_le_bytes());
    img[0x400..0x404].copy_from_slice(&0x2040_u32.to_le_bytes());
    img[0x40C..0x410].copy_from_slice(&0x2060_u32.to_le_bytes());
    img[0x410..0x414].copy_from_slice(&0x20A0_u32.to_le_bytes());
    img[0x440..0x448].copy_from_slice(&0x2080_u64.to_le_bytes());
    img[0x460..0x46C].copy_from_slice(b"d3d12_xs.dll");
    img[0x482..0x48E].copy_from_slice(b"DispatchMesh");
    img
}

fn build_fssm_xbch() -> Vec<u8> {
    let code: Vec<u8> = [
        (0x3F_u32 << 25) | (0x01 << 9) | 0xF0,
        (0x3E_u32 << 26) | (1 << 11) | 0x0F,
        0,
        (0x17F_u32 << 23) | (0x01 << 16),
    ]
    .iter()
    .flat_map(|w| w.to_le_bytes())
    .collect();

    let mut payload = vec![0xFFu8; 0x100 + code.len()];
    for slot in [0x08_usize, 0x10, 0x18, 0x20, 0x28, 0x30, 0x48, 0x60] {
        payload[slot..slot + 8].copy_from_slice(&0xDEAD_BEEF_DEAD_BEEF_u64.to_le_bytes());
    }
    payload[0x30..0x38].copy_from_slice(&0x70_u64.to_le_bytes());
    payload[0x70..0x78].copy_from_slice(&0xE0_u64.to_le_bytes());
    payload[0x78..0x80].copy_from_slice(&(code.len() as u64).to_le_bytes());
    payload[0xE0..0xE0 + code.len()].copy_from_slice(&code);

    let mut fssm = Vec::new();
    fssm.extend_from_slice(b"FSSM");
    fssm.extend_from_slice(&0x101_u32.to_le_bytes());
    fssm.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    fssm.extend_from_slice(&payload);

    let mut zenc = ZlibEncoder::new(Vec::new(), Compression::fast());
    let _ = zenc.write_all(&fssm);
    let zpacked = zenc.finish().unwrap_or_default();
    let mut xbch = Vec::new();
    xbch.extend_from_slice(b"XBCH");
    xbch.extend_from_slice(&3_u32.to_le_bytes());
    xbch.extend_from_slice(&(zpacked.len() as u64).to_le_bytes());
    xbch.extend_from_slice(&(fssm.len() as u64).to_le_bytes());
    xbch.extend_from_slice(&zpacked);
    xbch
}

fn build_synthetic_sgd5() -> Vec<u8> {
    let xbch = build_fssm_xbch();
    let mut dxil_part = vec![0u8; 0x18];
    dxil_part.extend_from_slice(b"XDAT");
    dxil_part.extend_from_slice(&1_u32.to_le_bytes());
    dxil_part.extend_from_slice(&0_u32.to_le_bytes());
    let xbch_off = u32::try_from(dxil_part.len() + 12).unwrap_or(0);
    dxil_part.extend_from_slice(&0x0D_u32.to_le_bytes());
    dxil_part.extend_from_slice(&xbch_off.to_le_bytes());
    dxil_part.extend_from_slice(&u32::try_from(xbch.len()).unwrap_or(0).to_le_bytes());
    dxil_part.extend_from_slice(&xbch);

    let total_dxbc = u32::try_from(36 + 8 + dxil_part.len()).unwrap_or(0);
    let mut dxbc = Vec::new();
    dxbc.extend_from_slice(b"DXBC");
    dxbc.extend_from_slice(&[0u8; 16]);
    dxbc.extend_from_slice(&1_u16.to_le_bytes());
    dxbc.extend_from_slice(&0_u16.to_le_bytes());
    dxbc.extend_from_slice(&total_dxbc.to_le_bytes());
    dxbc.extend_from_slice(&1_u32.to_le_bytes());
    dxbc.extend_from_slice(&36_u32.to_le_bytes());
    dxbc.extend_from_slice(b"DXIL");
    dxbc.extend_from_slice(&u32::try_from(dxil_part.len()).unwrap_or(0).to_le_bytes());
    dxbc.extend_from_slice(&dxil_part);

    let mut denc = DeflateEncoder::new(Vec::new(), Compression::fast());
    let _ = denc.write_all(&dxbc);
    let dpacked = denc.finish().unwrap_or_default();
    let n = u32::try_from(12 + dpacked.len()).unwrap_or(0);
    let mut archive = vec![0x01_u8, 4, b'p', b's', b'0', 0, 1];
    archive.extend_from_slice(&n.to_le_bytes());
    archive.extend_from_slice(&0x000D_DCE7_u32.to_le_bytes());
    archive.extend_from_slice(&n.to_le_bytes());
    archive.extend_from_slice(&u32::try_from(dxbc.len()).unwrap_or(0).to_le_bytes());
    archive.extend_from_slice(&dpacked);
    archive
}

#[test]
fn cli_runs_profile_bridge_pe_and_corpus_commands() -> Result<(), String> {
    let (ok, out, _) = run_cli(&["profile"])?;
    assert!(ok && out.contains("PairedWave32"));

    let (ok, out, _) = run_cli(&["bridge-check"])?;
    assert!(ok && out.contains("HostBridge ready"));

    let (ok, _, err) = run_cli(&["unknown-cmd"])?;
    assert!(!ok && err.to_ascii_lowercase().contains("usage"));

    let pe = TempFile::new("test.exe", &build_synthetic_pe64())?;
    let pe_str = pe.0.to_str().ok_or_else(|| String::from("utf8"))?;
    let (ok, out, _) = run_cli(&["inspect-pe", pe_str])?;
    assert!(ok && out.contains("d3d12_xs.dll") && out.contains("DispatchMesh"));
    let (ok, out, _) = run_cli(&["map-pe", pe_str])?;
    assert!(ok && out.contains("IAT Patched:"));

    let sgd5 = TempFile::new("test.sgd5", &build_synthetic_sgd5())?;
    let sgd5_str = sgd5.0.to_str().ok_or_else(|| String::from("utf8"))?;
    let (ok, out, _) = run_cli(&["inspect-corpus", sgd5_str])?;
    assert!(ok && out.contains("SGD5"));
    let (ok, out, _) = run_cli(&["decode-corpus", sgd5_str])?;
    assert!(ok && out.contains("Archive:"));
    let (ok, out, _) = run_cli(&["compile-corpus", sgd5_str])?;
    assert!(ok && out.contains("Compiled SPIR-V:  1 (VS=0, PS=1, CS=0)"));
    let (ok, out, _) = run_cli(&["snapshot", sgd5_str])?;
    assert!(ok && out.contains("Captured frames:  3"));

    let (ok, _, err) = run_cli(&["snapshot", "/nonexistent/missing.sgd5"])?;
    assert!(!ok && err.contains("does not exist"));
    Ok(())
}
