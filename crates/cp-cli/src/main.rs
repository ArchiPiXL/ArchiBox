//! Native Linux-first CLI for `clean-port`.
//!
//! Supports inspecting Xbox Series `SGD5` shader archives
//! and printing the active hardware profile.

mod compile_corpus;
mod corpus;
mod decode_corpus;
mod gfx_demo;
mod launch;
mod pe_inspect;
mod snapshot;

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
    let cmd = args.first().map(String::as_str);
    let target = args.get(1).map(String::as_str);
    match cmd {
        Some("profile") => {
            print_profile();
            ExitCode::SUCCESS
        }
        Some("bridge-check") => run_bridge_check(),
        Some("window") => run_window(),
        Some("window-gfx10") => gfx_demo::run_gfx10_window(),
        Some("snapshot") => snapshot::run_snapshot(target),
        Some("launch") => launch::run_launch(target),
        Some(other) => dispatch_path_cmd(other, target),
        None => {
            print_usage();
            ExitCode::FAILURE
        }
    }
}

fn dispatch_path_cmd(cmd: &str, path: Option<&str>) -> ExitCode {
    match cmd {
        "inspect-pe" => run_with_path(path, pe_inspect::inspect_file, pe_inspect::print_report),
        "map-pe" => run_with_path(path, pe_inspect::map_file, pe_inspect::print_map_report),
        "inspect-corpus" => run_with_path(path, corpus::inspect_file, corpus::print_report),
        "decode-corpus" => {
            run_with_path(path, decode_corpus::run_file, decode_corpus::print_report)
        }
        "compile-corpus" => {
            run_with_path(path, compile_corpus::run_file, compile_corpus::print_report)
        }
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
    let io = cp_io::IoToken::root();
    let mut dummy = [0u8; 16];
    match bridge.boot_image(&mut dummy) {
        Ok(boot) => {
            let _ = &io;
            let _ = bridge.dispatch_import(HleLibrary::XGameRuntime, "XGameRuntimeInitialize", 0);
            println!(
                "HostBridge ready: {} HLE modules bound, {} patches applied (cp-io boundary active)",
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
    eprintln!("  clean-port snapshot [optional-path-to-sgd5-archive]");
    eprintln!("  clean-port launch <path-to-pe64-exe>");
    eprintln!("  clean-port inspect-pe <path-to-pe64-exe>");
    eprintln!("  clean-port map-pe <path-to-pe64-exe>");
    eprintln!("  clean-port inspect-corpus <path-to-sgd5-archive>");
    eprintln!("  clean-port decode-corpus <path-to-sgd5-archive>");
    eprintln!("  clean-port compile-corpus <path-to-sgd5-archive>");
}
