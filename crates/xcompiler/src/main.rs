//! `xcompiler` unified CLI entry point.

use std::process::ExitCode;

use clap::{Parser, Subcommand};

use xcompiler::{
    CompilerBackend, ResolveOptions, llvm_supports_target, resolve_compiler, short_provider_label,
};
use xcompiler_core::print_table;

/// Unified portable compiler manager (`xllvm` + `xgcc`) for zero-Docker cross-compilation.
#[derive(Debug, Parser)]
#[command(name = "xcompiler", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// List available compiler backends (`xllvm` & `xgcc`).
    List,
    /// Print the live Target x Host support matrix across `xllvm` and `xgcc`.
    Matrix,
    /// Inspect host and managed compiler availability.
    Doctor,
    /// Resolve and install a compiler for a target using the 4-mode policy.
    Resolve {
        /// Target triple (Rust, LLVM, GNU, or Zig syntax).
        #[arg(long)]
        target: String,
        /// Preferred compiler backend (`llvm` or `gcc`).
        #[arg(long, default_value = "llvm")]
        backend: String,
        /// Allow fallback to the alternate backend if the preferred backend does not support `(host, target)`.
        #[arg(long, default_value_t = false)]
        fallback: bool,
        /// LLVM version to use if `xllvm` is selected.
        #[arg(long, default_value = xllvm::DEFAULT_LLVM_VERSION)]
        llvm_version: String,
    },
    /// Manage portable slim LLVM toolchains (same as `xllvm`).
    Llvm {
        #[command(subcommand)]
        command: xllvm::cli::LlvmCommand,
    },
    /// Manage portable cross-GCC toolchains (same as `xgcc`).
    Gcc {
        #[command(subcommand)]
        command: xgcc::cli::GccCommand,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::List => {
            println!("xllvm  LLVM (clang + lld) · cross-toolchains/llvm-slim");
            println!("       Linux, Windows, macOS, iOS, Android, OHOS, Wasm, eBPF");
            println!();
            println!("xgcc   GCC (cross) · xPack / cross-tools / messense / Arm / Espressif");
            println!("       Linux (gnu/musl), Windows MinGW, Embedded (arm/aarch64/riscv/xtensa)");
            ExitCode::SUCCESS
        }
        Commands::Matrix => {
            let mut rows = Vec::new();
            for spec in xgcc::SUPPORTED_TARGETS {
                let llvm_cell = if llvm_supports_target(spec.target) {
                    "yes".to_string()
                } else {
                    "no".to_string()
                };
                let mut row = vec![spec.target.to_string(), llvm_cell];
                for host in xgcc::KNOWN_HOSTS {
                    let cell = match xgcc::resolve_gcc_download(*spec, host) {
                        Ok(dl) => short_provider_label(dl.provider).to_string(),
                        Err(_) => "-".to_string(),
                    };
                    row.push(cell);
                }
                rows.push(row);
            }
            print_table(
                &[
                    "TARGET",
                    "XLLVM (ALL 6)",
                    "XGCC:LINUX-X64",
                    "XGCC:LINUX-ARM64",
                    "XGCC:DARWIN-ARM64",
                    "XGCC:DARWIN-X64",
                    "XGCC:WIN-X64",
                    "XGCC:WIN-ARM64",
                ],
                rows,
            );
            ExitCode::SUCCESS
        }
        Commands::Doctor => {
            let llvm_cache = xllvm::default_cache_dir();
            let gcc_cache = xgcc::default_cache_dir();
            let mut rows = Vec::new();
            match xllvm::detect_host_llvm() {
                Some(tc) => rows.push(vec![
                    "Host LLVM".to_string(),
                    "ready".to_string(),
                    tc.clang.display().to_string(),
                    tc.version,
                ]),
                None => rows.push(vec![
                    "Host LLVM".to_string(),
                    "missing (or no lld)".to_string(),
                    "-".to_string(),
                    "-".to_string(),
                ]),
            }
            match xllvm::find_managed_llvm(&llvm_cache, xllvm::DEFAULT_LLVM_VERSION) {
                Some(tc) => rows.push(vec![
                    format!("xllvm ({})", xllvm::DEFAULT_LLVM_VERSION),
                    "installed".to_string(),
                    tc.clang.display().to_string(),
                    tc.version,
                ]),
                None => rows.push(vec![
                    format!("xllvm ({})", xllvm::DEFAULT_LLVM_VERSION),
                    "not installed".to_string(),
                    llvm_cache.display().to_string(),
                    "run `xcompiler llvm install`".to_string(),
                ]),
            }
            for spec in xgcc::SUPPORTED_TARGETS {
                if let Some(tc) = xgcc::find_installed_gcc(&gcc_cache, *spec) {
                    rows.push(vec![
                        format!("xgcc ({})", spec.target),
                        "installed".to_string(),
                        tc.gcc.display().to_string(),
                        tc.version,
                    ]);
                }
            }
            print_table(&["COMPILER", "STATUS", "PATH", "DETAILS"], rows);
            ExitCode::SUCCESS
        }
        Commands::Llvm { command } => xllvm::cli::run(command),
        Commands::Gcc { command } => xgcc::cli::run(command),
        Commands::Resolve {
            target,
            backend,
            fallback,
            llvm_version,
        } => {
            let preferred = match CompilerBackend::parse(&backend) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("[xcompiler] error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let opts = ResolveOptions {
                backend: preferred,
                fallback,
                llvm_version,
                ..ResolveOptions::default()
            };
            match resolve_compiler(&target, &opts) {
                Ok(tc) => {
                    println!("{}", tc.c_compiler().display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("[xcompiler] error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
