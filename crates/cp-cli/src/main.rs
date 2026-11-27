//! Native Linux-first CLI for `clean-port`.
//!
//! Supports inspecting Xbox Series `SGD5` shader archives
//! and printing the active hardware profile.

mod compile_corpus;
mod corpus;
mod decode_corpus;
mod gfx_demo;
mod pe_inspect;

use cp_config::RuntimeConfig;
use cp_hle::{HleLibrary, HostBridge, VirtualFs, XMemArena};
use cp_patches::PatchRegistry;
use cp_spirv::gradient::{emit_gradient_triangle_vs, emit_passthrough_color_ps};
use cp_vk_sys::window::{WindowConfig, run_triangle_window};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("profile") => {
            print_profile();
            ExitCode::SUCCESS
        }
        Some("bridge-check") => run_bridge_check(),
        Some("window") => run_window(),
        Some("window-gfx10") => gfx_demo::run_gfx10_window(),
        Some("inspect-pe") => run_with_path(
            args.get(1).map(String::as_str),
            pe_inspect::inspect_file,
            pe_inspect::print_report,
        ),
        Some("map-pe") => run_with_path(
            args.get(1).map(String::as_str),
            pe_inspect::map_file,
            pe_inspect::print_map_report,
        ),
        Some("inspect-corpus") => run_with_path(
            args.get(1).map(String::as_str),
            corpus::inspect_file,
            corpus::print_report,
        ),
        Some("decode-corpus") => run_with_path(
            args.get(1).map(String::as_str),
            decode_corpus::run_file,
            decode_corpus::print_report,
        ),
        Some("compile-corpus") => run_with_path(
            args.get(1).map(String::as_str),
            compile_corpus::run_file,
            compile_corpus::print_report,
        ),
        _ => {
            print_usage();
            ExitCode::FAILURE
        }
    }
}

fn print_profile() {
    let cfg = RuntimeConfig::linux_nvidia_ada_30g();
    println!("clean-port host profile: {cfg:#?}");
}

fn run_bridge_check() -> ExitCode {
    let vfs = VirtualFs::new(
        PathBuf::from("/mnt/game"),
        PathBuf::from("/tmp/cp-temp"),
        PathBuf::from("/tmp/cp-user"),
    );
    let mut bridge = HostBridge::new(vfs, XMemArena::new(16 * 1024 * 1024), PatchRegistry::new());
    let mut dummy = [0u8; 16];
    match bridge.boot_image(&mut dummy) {
        Ok(boot) => {
            let _ = bridge.dispatch_import(HleLibrary::XGameRuntime, "XGameRuntimeInitialize", 0);
            println!(
                "HostBridge ready: {} HLE modules bound, {} patches applied",
                boot.modules_bound, boot.patches_applied
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("bridge-check failed: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_with_path<T>(
    path: Option<&str>,
    run: impl FnOnce(&str) -> Result<T, String>,
    print: impl FnOnce(&str, &T),
) -> ExitCode {
    let Some(archive_path) = path else {
        eprintln!("error: missing archive path");
        print_usage();
        return ExitCode::FAILURE;
    };
    match run(archive_path) {
        Ok(report) => {
            print(archive_path, &report);
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_window() -> ExitCode {
    let vs = emit_gradient_triangle_vs();
    let ps = emit_passthrough_color_ps();
    match run_triangle_window(WindowConfig::default(), &vs, &ps) {
        Ok(frames) => {
            println!("Presented {frames} Vulkan swapchain frame(s)");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("window failed: {err}");
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  clean-port profile");
    eprintln!("  clean-port bridge-check");
    eprintln!("  clean-port window");
    eprintln!("  clean-port window-gfx10");
    eprintln!("  clean-port inspect-pe <path-to-pe64-exe>");
    eprintln!("  clean-port map-pe <path-to-pe64-exe>");
    eprintln!("  clean-port inspect-corpus <path-to-sgd5-archive>");
    eprintln!("  clean-port decode-corpus <path-to-sgd5-archive>");
    eprintln!("  clean-port compile-corpus <path-to-sgd5-archive>");
}
