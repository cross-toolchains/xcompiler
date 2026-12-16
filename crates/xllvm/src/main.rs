//! `xllvm` CLI entry point.

use std::process::ExitCode;

use clap::Parser;

/// Portable slim LLVM (`clang` + `lld` + binutils) manager.
#[derive(Debug, Parser)]
#[command(name = "xllvm", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: xllvm::cli::LlvmCommand,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    xllvm::cli::run(cli.command)
}
