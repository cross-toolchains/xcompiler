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
    /// Install a portable LLVM or GCC toolchain.
    Install {
        #[command(subcommand)]
        backend: InstallBackend,
    },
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
}

#[derive(Debug, Subcommand)]
enum InstallBackend {
    /// Install portable slim LLVM (`clang` + `lld` + binutils).
    Llvm {
        /// LLVM version to install.
        #[arg(default_value = xllvm::DEFAULT_LLVM_VERSION)]
        version: String,
        /// Upstream source (`slim` or `kernel-org`).
        #[arg(long, default_value = "slim")]
        source: String,
        /// Optional target triple (required only when `--fallback` is set).
        #[arg(long)]
        target: Option<String>,
        /// Fallback to `xgcc` if `xllvm` does not support `--target`.
        #[arg(long, default_value_t = false)]
        fallback: bool,
    },
    /// Install portable cross-GCC (`x86_64-pc-windows-gnu`, `aarch64-unknown-linux-gnu`, `arm-none-eabi`, etc.).
    Gcc {
        /// Target triple.
        #[arg(long)]
        target: String,
        /// Fallback to `xllvm` if `xgcc` has no prebuilt toolchain for `(host, target)`.
        #[arg(long, default_value_t = false)]
        fallback: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::List => {
            let rows = vec![
                vec![
                    "xllvm".to_string(),
                    "LLVM (clang + lld)".to_string(),
                    "All OS targets (Linux / Win MSVC & gnullvm / macOS / iOS / Android / OHOS / Wasm)".to_string(),
                    "cross-toolchains/llvm-slim".to_string(),
                ],
                vec![
                    "xgcc".to_string(),
                    "GCC (cross)".to_string(),
                    "Linux (gnu/musl), Windows MinGW (`*-pc-windows-gnu`), Embedded bare-metal (`arm`/`aarch64`/`riscv`/`xtensa`)".to_string(),
                    "xPack / cross-tools / messense / Arm / Espressif".to_string(),
                ],
            ];
            print_table(&["TOOL", "ENGINE", "TARGETS", "UPSTREAM"], rows);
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
                    "run `xcompiler install llvm`".to_string(),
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
        Commands::Install { backend } => match backend {
            InstallBackend::Llvm {
                version,
                source,
                target,
                fallback,
            } => {
                let src = match xllvm::LlvmSource::parse(&source) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("[xcompiler] error: {e}");
                        return ExitCode::FAILURE;
                    }
                };
                if let Some(t) = target {
                    let opts = ResolveOptions {
                        backend: CompilerBackend::Llvm,
                        fallback,
                        llvm_version: version,
                        llvm_source: src,
                        ..ResolveOptions::default()
                    };
                    return match resolve_compiler(&t, &opts) {
                        Ok(tc) => {
                            println!("{}", tc.c_compiler().display());
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            eprintln!("[xcompiler] error: {e}");
                            ExitCode::FAILURE
                        }
                    };
                }
                let opts = xllvm::InstallOptions {
                    version,
                    source: src,
                    ..xllvm::InstallOptions::default()
                };
                match xllvm::install_llvm(&opts) {
                    Ok(_) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("[xcompiler] error: {e}");
                        ExitCode::FAILURE
                    }
                }
            }
            InstallBackend::Gcc { target, fallback } => {
                let opts = ResolveOptions {
                    backend: CompilerBackend::Gcc,
                    fallback,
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
        },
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
