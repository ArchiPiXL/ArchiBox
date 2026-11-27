//! Parallel GFX10 -> IR -> SPIR-V 1.6 corpus compiler & `spirv-val` benchmark.

use cp_gfx10::decode_program;
use cp_ir::{ShaderStage, emit_stage_spirv, lift_gfx10};
use cp_pe::{Container, FourCC, HwStage, Sgd5Record, extract_native_programs};
use cp_spirv::validate_vulkan13;
use rayon::prelude::*;
use std::fs;
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub(crate) struct CompileReport {
    total_programs: usize,
    compiled_ok: usize,
    vertex_ok: usize,
    fragment_ok: usize,
    compute_ok: usize,
    lift_failed: usize,
    spirv_words: u64,
    validated_ok: usize,
    validated_err: usize,
    first_error: Option<String>,
    elapsed: Duration,
}

impl CompileReport {
    fn merge(mut self, other: Self) -> Self {
        self.total_programs += other.total_programs;
        self.compiled_ok += other.compiled_ok;
        self.vertex_ok += other.vertex_ok;
        self.fragment_ok += other.fragment_ok;
        self.compute_ok += other.compute_ok;
        self.lift_failed += other.lift_failed;
        self.spirv_words += other.spirv_words;
        self.validated_ok += other.validated_ok;
        self.validated_err += other.validated_err;
        if self.first_error.is_none() {
            self.first_error = other.first_error;
        }
        self
    }
}

pub(crate) fn run_file(path: &str) -> Result<CompileReport, String> {
    let started = Instant::now();
    let archive = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    let records = cp_pe::sgd5::scan_records(&archive);
    let mut report = records
        .par_iter()
        .enumerate()
        .map(|(idx, rec)| compile_record(idx, rec))
        .reduce(CompileReport::default, CompileReport::merge);
    report.elapsed = started.elapsed();
    Ok(report)
}

pub(crate) fn print_report(path: &str, report: &CompileReport) {
    println!("Archive:          {path}");
    println!("Elapsed:          {:.2?}", report.elapsed);
    println!("Total programs:   {}", report.total_programs);
    println!(
        "Compiled SPIR-V:  {} (VS={}, PS={}, CS={})",
        report.compiled_ok, report.vertex_ok, report.fragment_ok, report.compute_ok
    );
    println!("Lift failures:    {}", report.lift_failed);
    println!("SPIR-V words:     {}", report.spirv_words);
    println!(
        "spirv-val sample: {}/{} valid",
        report.validated_ok,
        report.validated_ok + report.validated_err
    );
    if let Some(err) = &report.first_error {
        println!("First error:      {err}");
    }
}

fn compile_record(index: usize, record: &Sgd5Record<'_>) -> CompileReport {
    let mut report = CompileReport::default();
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
    let check_val = index.is_multiple_of(250);
    for prog in programs {
        let stage = map_hw_stage(prog.stage);
        compile_one(&mut report, &prog.code, stage, check_val);
    }
    report
}

const fn map_hw_stage(hw: HwStage) -> ShaderStage {
    match hw {
        HwStage::Ps => ShaderStage::Fragment,
        HwStage::Vs | HwStage::Gs | HwStage::Es | HwStage::Hs | HwStage::Ls => ShaderStage::Vertex,
        HwStage::Cs | HwStage::Ms => ShaderStage::Compute,
    }
}

fn compile_one(report: &mut CompileReport, code: &[u8], stage: ShaderStage, check_val: bool) {
    report.total_programs += 1;
    let Ok(insts) = decode_program(code) else {
        report.lift_failed += 1;
        return;
    };
    match lift_gfx10(&insts, [64, 1, 1]) {
        Ok(ir) => {
            let spirv = emit_stage_spirv(&ir, stage);
            report.compiled_ok += 1;
            match stage {
                ShaderStage::Vertex => report.vertex_ok += 1,
                ShaderStage::Fragment => report.fragment_ok += 1,
                ShaderStage::Compute => report.compute_ok += 1,
            }
            report.spirv_words += u64::try_from(spirv.len()).unwrap_or(0);
            if check_val {
                validate_sample(report, &spirv);
            }
        }
        Err(err) => {
            report.lift_failed += 1;
            record_error(report, err.to_string());
        }
    }
}

fn validate_sample(report: &mut CompileReport, spirv: &[u32]) {
    match validate_vulkan13(spirv) {
        Ok(()) => report.validated_ok += 1,
        Err(err) => {
            report.validated_err += 1;
            record_error(report, err);
        }
    }
}

fn record_error(report: &mut CompileReport, err: String) {
    if report.first_error.is_none() {
        report.first_error = Some(err);
    }
}
