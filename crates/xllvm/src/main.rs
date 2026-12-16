//! `xllvm` CLI entry point.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use xcompiler_core::{host_triple, print_table};
use xllvm::{
    DEFAULT_LLVM_VERSION, InstallOptions, LlvmSource, default_cache_dir, detect_host_llvm,
    find_managed_llvm, install_llvm, list_available_versions, llvm_download_url,
    resolve_or_install,
};

/// Portable slim LLVM (`clang` + `lld` + binutils) manager.
#[derive(Debug, Parser)]
#[command(name = "xllvm", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// List available LLVM versions for the current host.
    List {
        /// Upstream source (`slim` or `kernel-org`).
        #[arg(long, default_value = "slim")]
        source: String,
        /// Maximum number of recent versions to display (ignored when `--all` is set).
        #[arg(short = 'n', long, default_value_t = 10)]
        limit: usize,
        /// Display all available versions without truncation.
        #[arg(long)]
        all: bool,
        /// Show full download URLs.
        #[arg(long)]
        urls: bool,
    },
    /// Download and install a portable slim LLVM toolchain.
    Install(InstallArgs),
    /// Print the resolved `clang` binary path (prefers healthy host LLVM unless `--managed`).
    Path(ResolveArgs),
    /// Print shell environment exports (`CC`, `CXX`, `AR`, `PATH`).
    Env(ResolveArgs),
    /// Inspect host and managed LLVM availability.
    Doctor,
}

#[derive(Debug, Args)]
struct InstallArgs {
    /// LLVM version to install.
    #[arg(default_value = DEFAULT_LLVM_VERSION)]
    version: String,

    /// Upstream source (`slim` or `kernel-org`).
    #[arg(long, default_value = "slim")]
    source: String,

    /// Cache directory (default: `~/.cache/xllvm`).
    #[arg(long)]
    cache_dir: Option<PathBuf>,

    /// Print verbose output.
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Debug, Args)]
struct ResolveArgs {
    /// LLVM version when using managed toolchain.
    #[arg(long, default_value = DEFAULT_LLVM_VERSION)]
    version: String,

    /// Force using managed `xllvm` instead of host LLVM.
    #[arg(long)]
    managed: bool,

    /// Cache directory (default: `~/.cache/xllvm`).
    #[arg(long)]
    cache_dir: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::List {
            source,
            limit,
            all,
            urls,
        } => {
            let src = match LlvmSource::parse(&source) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[xllvm] error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let host = match host_triple() {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("[xllvm] error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let versions = match list_available_versions(src, host) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("[xllvm] error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let cache_dir = default_cache_dir();
            let total = versions.len();
            let shown = if all {
                &versions[..]
            } else {
                &versions[..total.min(limit)]
            };
            println!("LLVM versions ({source} · {host})");
            let max_ver_len = shown.iter().map(|v| v.len()).max().unwrap_or(0);
            for v in shown {
                let Ok((url, _)) = llvm_download_url(v, src, host) else {
                    continue;
                };
                let installed = find_managed_llvm(&cache_dir, v).is_some();
                let is_default = v == DEFAULT_LLVM_VERSION;
                let marker = if installed { "*" } else { " " };
                let mut tags = Vec::new();
                if is_default {
                    tags.push("default");
                }
                if installed {
                    tags.push("installed");
                }
                let tag_suffix = if tags.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", tags.join(", "))
                };
                if urls {
                    println!("{marker} {v:<max_ver_len$}  {url}{tag_suffix}");
                } else {
                    println!("{marker} {v}{tag_suffix}");
                }
            }
            if !all && total > shown.len() {
                eprintln!(
                    "Showing latest {} of {total} versions (use `--all` or `--limit <N>` to see more).",
                    shown.len()
                );
            }
            ExitCode::SUCCESS
        }
        Commands::Install(args) => {
            let source = match LlvmSource::parse(&args.source) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[xllvm] error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let opts = InstallOptions {
                version: args.version,
                source,
                cache_dir: args.cache_dir.unwrap_or_else(default_cache_dir),
                verbose: args.verbose,
            };
            match install_llvm(&opts) {
                Ok(tc) => {
                    if args.verbose {
                        eprintln!("[xllvm] ready: {} ({})", tc.clang.display(), tc.version);
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("[xllvm] error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Path(args) => {
            let opts = InstallOptions {
                version: args.version,
                cache_dir: args.cache_dir.unwrap_or_else(default_cache_dir),
                ..InstallOptions::default()
            };
            match resolve_or_install(&opts, args.managed) {
                Ok(tc) => {
                    println!("{}", tc.clang.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("[xllvm] error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Env(args) => {
            let opts = InstallOptions {
                version: args.version,
                cache_dir: args.cache_dir.unwrap_or_else(default_cache_dir),
                ..InstallOptions::default()
            };
            match resolve_or_install(&opts, args.managed) {
                Ok(tc) => {
                    let bin_dir = tc.clang.parent().unwrap_or(&tc.root);
                    println!("export CC=\"{}\"", tc.clang.display());
                    println!("export CXX=\"{}\"", tc.clangxx.display());
                    if let Some(ar) = &tc.ar {
                        println!("export AR=\"{}\"", ar.display());
                    }
                    println!("export PATH=\"{}:$PATH\"", bin_dir.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("[xllvm] error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Doctor => {
            let cache_dir = default_cache_dir();
            let mut rows = Vec::new();
            match detect_host_llvm() {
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
            match find_managed_llvm(&cache_dir, DEFAULT_LLVM_VERSION) {
                Some(tc) => rows.push(vec![
                    format!("Managed ({DEFAULT_LLVM_VERSION})"),
                    "installed".to_string(),
                    tc.clang.display().to_string(),
                    tc.version,
                ]),
                None => rows.push(vec![
                    format!("Managed ({DEFAULT_LLVM_VERSION})"),
                    "not installed".to_string(),
                    cache_dir.display().to_string(),
                    "run `xllvm install`".to_string(),
                ]),
            }
            print_table(&["TOOLCHAIN", "STATUS", "PATH", "DETAILS"], rows);
            ExitCode::SUCCESS
        }
    }
}
