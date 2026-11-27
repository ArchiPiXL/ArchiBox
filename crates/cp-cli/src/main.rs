//! Native Linux-first CLI for `clean-port`.
//!
//! Supports inspecting Xbox Series `SGD5` shader archives
//! and printing the active hardware profile.

mod compile_corpus;
mod corpus;
mod decode_corpus;

use cp_config::RuntimeConfig;
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("profile") => {
            print_profile();
            ExitCode::SUCCESS
        }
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

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  clean-port profile");
    eprintln!("  clean-port inspect-corpus <path-to-sgd5-archive>");
    eprintln!("  clean-port decode-corpus <path-to-sgd5-archive>");
    eprintln!("  clean-port compile-corpus <path-to-sgd5-archive>");
}
