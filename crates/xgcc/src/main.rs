//! `xgcc` CLI entry point.

use std::process::ExitCode;

use clap::Parser;

/// Portable prebuilt cross-GCC toolchain manager (Linux gnu/musl, MinGW-w64 & embedded bare-metal).
#[derive(Debug, Parser)]
#[command(name = "xgcc", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: xgcc::cli::GccCommand,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    xgcc::cli::run(cli.command)
}
