//! Parallel GFX10 decode benchmark across all native programs in an `SGD5` archive.

use cp_gfx10::{Encoding, decode_program};
use cp_ir::cfg::build_cfg;
use cp_pe::{Container, FourCC, Sgd5Record, extract_native_programs};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fs;
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub(crate) struct DecodeReport {
    programs_ok: usize,
    programs_err: usize,
    total_instructions: u64,
    total_blocks: u64,
    total_back_edges: u64,
    first_error: Option<String>,
    by_encoding: BTreeMap<Encoding, u64>,
    elapsed: Duration,
}

impl DecodeReport {
    fn merge(mut self, other: Self) -> Self {
        self.programs_ok += other.programs_ok;
        self.programs_err += other.programs_err;
        self.total_instructions += other.total_instructions;
        self.total_blocks += other.total_blocks;
        self.total_back_edges += other.total_back_edges;
        if self.first_error.is_none() {
            self.first_error = other.first_error;
        }
        for (enc, count) in other.by_encoding {
            *self.by_encoding.entry(enc).or_insert(0) += count;
        }
        self
    }
}

pub(crate) fn run_file(path: &str) -> Result<DecodeReport, String> {
    let started = Instant::now();
    let archive = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    let records = cp_pe::sgd5::scan_records(&archive);
    let mut report = records
        .par_iter()
        .map(decode_record)
        .reduce(DecodeReport::default, DecodeReport::merge);
    report.elapsed = started.elapsed();
    Ok(report)
}

pub(crate) fn print_report(path: &str, report: &DecodeReport) {
    println!("Archive:            {path}");
    println!("Elapsed:            {:.2?}", report.elapsed);
    println!("Programs decoded:   {}", report.programs_ok);
    println!("Decode failures:    {}", report.programs_err);
    println!("Total instructions: {}", report.total_instructions);
    println!("CFG basic blocks:   {}", report.total_blocks);
    println!("CFG loop backedges: {}", report.total_back_edges);
    if let Some(err) = &report.first_error {
        println!("First error:        {err}");
    }
    for (enc, count) in &report.by_encoding {
        println!("  {enc:?}: {count}");
    }
}

fn decode_record(record: &Sgd5Record<'_>) -> DecodeReport {
    let mut report = DecodeReport::default();
    let Ok(bytes) = record.unpack() else {
        return report;
    };
    let Ok(container) = Container::parse(&bytes) else {
        return report;
    };
    let Some(dxil) = container.part(FourCC::DXIL).or_else(|| container.part(FourCC::STAT)) else {
        return report;
    };
    let Ok(programs) = extract_native_programs(dxil.data) else {
        return report;
    };
    for prog in programs {
        accumulate_program(&mut report, record.name.unwrap_or("<unnamed>"), &prog.code);
    }
    report
}

fn accumulate_program(report: &mut DecodeReport, name: &str, code: &[u8]) {
    match decode_program(code) {
        Ok(insts) => {
            let cfg = build_cfg(&insts);
            report.programs_ok += 1;
            report.total_instructions += u64::try_from(insts.len()).unwrap_or(0);
            report.total_blocks += u64::try_from(cfg.blocks.len()).unwrap_or(0);
            report.total_back_edges += u64::try_from(cfg.back_edges).unwrap_or(0);
            for inst in insts {
                *report.by_encoding.entry(inst.encoding).or_insert(0) += 1;
            }
        }
        Err(err) => {
            report.programs_err += 1;
            if report.first_error.is_none() {
                report.first_error = Some(format!("{name}: {err}"));
            }
        }
    }
}
