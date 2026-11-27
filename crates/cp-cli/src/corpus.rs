//! Parallel `SGD5` / `DXBC` / `FSSM` shader corpus inspector.

use cp_pe::{Container, FourCC, HwStage, Sgd5Record, extract_native_programs};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fs;
use std::time::{Duration, Instant};

/// Aggregate statistics produced by scanning an Xbox shader archive.
#[derive(Debug, Default)]
pub(crate) struct CorpusReport {
    /// Total `SGD5` records located in the file.
    total_records: usize,
    /// Records successfully decompressed and parsed as `DXBC`.
    valid_dxbc: usize,
    /// Native GFX10 stage programs extracted from `XDAT` / `FSSM`.
    native_programs: usize,
    /// Count of Wave64 native programs (requires pairing on NVIDIA Wave32).
    wave64_programs: usize,
    /// Count of Wave32 native programs.
    wave32_programs: usize,
    /// Total GFX10 machine-code bytes across all native programs.
    total_code_bytes: u64,
    /// Number of records that failed decompression or parsing.
    errors: usize,
    /// Native program counts grouped by hardware stage.
    by_stage: BTreeMap<HwStage, usize>,
    /// Wall-clock duration of the parallel scan.
    elapsed: Duration,
}

impl CorpusReport {
    fn merge(mut self, other: Self) -> Self {
        self.total_records += other.total_records;
        self.valid_dxbc += other.valid_dxbc;
        self.native_programs += other.native_programs;
        self.wave64_programs += other.wave64_programs;
        self.wave32_programs += other.wave32_programs;
        self.total_code_bytes += other.total_code_bytes;
        self.errors += other.errors;
        for (stage, count) in other.by_stage {
            *self.by_stage.entry(stage).or_insert(0) += count;
        }
        self
    }
}

/// Reads `path` and inspects every `SGD5` shader record in parallel.
///
/// # Errors
/// Returns an error string if the archive cannot be read from disk.
pub(crate) fn inspect_file(path: &str) -> Result<CorpusReport, String> {
    let started = Instant::now();
    let archive = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    let records = cp_pe::sgd5::scan_records(&archive);
    let mut report = records
        .par_iter()
        .map(inspect_record)
        .reduce(CorpusReport::default, CorpusReport::merge);
    report.elapsed = started.elapsed();
    Ok(report)
}

/// Prints a concise human-readable summary of `report`.
pub(crate) fn print_report(path: &str, report: &CorpusReport) {
    println!("Archive:          {path}");
    println!("Elapsed:          {:.2?}", report.elapsed);
    println!("SGD5 records:     {}", report.total_records);
    println!("Valid DXBC:       {}", report.valid_dxbc);
    println!("Native GFX10:     {}", report.native_programs);
    println!(
        "Wave width:       Wave64={}  Wave32={}",
        report.wave64_programs, report.wave32_programs
    );
    println!("GFX10 code bytes: {} bytes", report.total_code_bytes);
    println!("Parse errors:     {}", report.errors);
    for (stage, count) in &report.by_stage {
        println!("  Stage {stage:?}: {count}");
    }
}

fn inspect_record(record: &Sgd5Record<'_>) -> CorpusReport {
    let mut stats = CorpusReport {
        total_records: 1,
        ..CorpusReport::default()
    };
    let Ok(bytes) = record.unpack() else {
        stats.errors = 1;
        return stats;
    };
    let Ok(container) = Container::parse(&bytes) else {
        stats.errors = 1;
        return stats;
    };
    stats.valid_dxbc = 1;
    let Some(dxil_part) = container.part(FourCC::DXIL).or_else(|| container.part(FourCC::STAT)) else {
        return stats;
    };
    let Ok(programs) = extract_native_programs(dxil_part.data) else {
        stats.errors = 1;
        return stats;
    };
    for prog in programs {
        stats.native_programs += 1;
        stats.total_code_bytes += u64::try_from(prog.code.len()).unwrap_or(0);
        if prog.wave64 {
            stats.wave64_programs += 1;
        } else {
            stats.wave32_programs += 1;
        }
        *stats.by_stage.entry(prog.stage).or_insert(0) += 1;
    }
    stats
}
