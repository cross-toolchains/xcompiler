//! `xcompiler` — Unified portable compiler manager (`xllvm` + `xgcc`) for
//! zero-Docker cross-compilation.

pub use xcompiler_core;
pub use xgcc;
pub use xllvm;

use std::path::{Path, PathBuf};

/// Preferred compiler backend in the `xcompiler` dispatcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompilerBackend {
    Llvm,
    Gcc,
}

impl CompilerBackend {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "llvm" | "clang" | "xllvm" => Ok(Self::Llvm),
            "gcc" | "gnu" | "xgcc" => Ok(Self::Gcc),
            other => Err(format!(
                "unknown compiler backend `{other}` (expected `llvm` or `gcc`)"
            )),
        }
    }
}

/// Resolution policy for [`resolve_compiler`] and [`plan_compiler_backend`].
///
/// The two orthogonal fields `(backend, fallback)` represent the 4 exact modes:
/// - `backend: Llvm, fallback: false` → **strict llvm**
/// - `backend: Gcc,  fallback: false` → **strict gcc**
/// - `backend: Llvm, fallback: true`  → **llvm first, fallback gcc**
/// - `backend: Gcc,  fallback: true`  → **gcc first, fallback llvm**
#[derive(Debug, Clone)]
pub struct ResolveOptions {
    pub backend: CompilerBackend,
    /// When `false` (default), unsupported `(host, target)` combinations fail strictly.
    /// When `true`, falls back to the alternate backend if available.
    pub fallback: bool,
    pub llvm_version: String,
    pub llvm_source: xllvm::LlvmSource,
    pub llvm_cache_dir: PathBuf,
    pub gcc_cache_dir: PathBuf,
}

impl Default for ResolveOptions {
    fn default() -> Self {
        Self {
            backend: CompilerBackend::Llvm,
            fallback: false,
            llvm_version: xllvm::DEFAULT_LLVM_VERSION.to_string(),
            llvm_source: xllvm::LlvmSource::Slim,
            llvm_cache_dir: xllvm::default_cache_dir(),
            gcc_cache_dir: xgcc::default_cache_dir(),
        }
    }
}

/// A resolved host compiler toolchain ready to be paired with `xsysroot` in `xforge`.
#[derive(Debug, Clone)]
pub enum ResolvedCompiler {
    Llvm(xllvm::LlvmToolchain),
    Gcc(xgcc::GccToolchain),
}

impl ResolvedCompiler {
    pub fn backend(&self) -> CompilerBackend {
        match self {
            Self::Llvm(_) => CompilerBackend::Llvm,
            Self::Gcc(_) => CompilerBackend::Gcc,
        }
    }

    pub fn c_compiler(&self) -> &Path {
        match self {
            Self::Llvm(tc) => &tc.clang,
            Self::Gcc(tc) => &tc.gcc,
        }
    }

    pub fn cxx_compiler(&self) -> &Path {
        match self {
            Self::Llvm(tc) => &tc.clangxx,
            Self::Gcc(tc) => &tc.gxx,
        }
    }
}

/// Returns `true` if portable `xllvm` (`cross-toolchains/llvm-slim`) includes a backend for `target`.
///
/// Architectures excluded from standard upstream LLVM (such as `xtensa`, `m68k`, `sh4`,
/// `microblaze`, `or1k`, `alpha`) return `false` so `llvm first, fallback gcc` can route
/// them cleanly to `xgcc`.
pub fn llvm_supports_target(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    for unsupported in ["xtensa", "m68k", "sh4", "microblaze", "or1k", "alpha"] {
        if lower.starts_with(unsupported) {
            return false;
        }
    }
    if let Ok(parsed) = xtarget::Target::parse_loose(target) {
        let arch = parsed.rust_cfg().arch;
        if matches!(arch, "xtensa" | "m68k" | "avr") {
            return false;
        }
    }
    true
}

/// Pure planning function: decides which [`CompilerBackend`] will be selected for
/// `(target, host)` under `opts` without performing any downloads or disk I/O.
pub fn plan_compiler_backend(
    target: &str,
    host: &str,
    backend: CompilerBackend,
    fallback: bool,
) -> Result<CompilerBackend, String> {
    let llvm_ok = llvm_supports_target(target);
    let gcc_ok = xgcc::find_spec(target)
        .and_then(|spec| xgcc::resolve_gcc_download(spec, host))
        .is_ok();

    match (backend, fallback) {
        (CompilerBackend::Llvm, false) => {
            if llvm_ok {
                Ok(CompilerBackend::Llvm)
            } else {
                Err(format!(
                    "xllvm does not support target `{target}` (pass `--fallback` to allow fallback to xgcc)"
                ))
            }
        }
        (CompilerBackend::Gcc, false) => {
            if gcc_ok {
                Ok(CompilerBackend::Gcc)
            } else {
                Err(format!(
                    "xgcc has no prebuilt toolchain for `{target}` on host `{host}` (pass `--fallback` to allow fallback to xllvm)"
                ))
            }
        }
        (CompilerBackend::Llvm, true) => {
            if llvm_ok {
                Ok(CompilerBackend::Llvm)
            } else if gcc_ok {
                Ok(CompilerBackend::Gcc)
            } else {
                Err(format!(
                    "neither xllvm nor xgcc supports target `{target}` on host `{host}`"
                ))
            }
        }
        (CompilerBackend::Gcc, true) => {
            if gcc_ok {
                Ok(CompilerBackend::Gcc)
            } else if llvm_ok {
                Ok(CompilerBackend::Llvm)
            } else {
                Err(format!(
                    "neither xgcc nor xllvm supports target `{target}` on host `{host}`"
                ))
            }
        }
    }
}

/// Resolves and installs (if not already cached) the compiler for `target` on the current host
/// according to the 4-mode policy in [`ResolveOptions`].
pub fn resolve_compiler(target: &str, opts: &ResolveOptions) -> Result<ResolvedCompiler, String> {
    let host = xcompiler_core::host_triple()?;
    let chosen = plan_compiler_backend(target, host, opts.backend, opts.fallback)?;
    match chosen {
        CompilerBackend::Llvm => {
            let llvm_opts = xllvm::InstallOptions {
                version: opts.llvm_version.clone(),
                source: opts.llvm_source,
                cache_dir: opts.llvm_cache_dir.clone(),
                verbose: false,
            };
            xllvm::install_llvm(&llvm_opts).map(ResolvedCompiler::Llvm)
        }
        CompilerBackend::Gcc => {
            xgcc::install_gcc(target, &opts.gcc_cache_dir).map(ResolvedCompiler::Gcc)
        }
    }
}

/// Short label for an upstream provider cell in the support matrix.
pub fn short_provider_label(provider: &str) -> &'static str {
    match provider {
        p if p.starts_with("xpack-dev-tools/") => "xPack",
        "cross-tools/gnu-cross" => "gnu-cross",
        "cross-tools/musl-cross" => "musl-cross",
        "messense/homebrew-macos-cross-toolchains" => "messense",
        "Arm GNU Toolchain" => "Arm",
        "espressif/crosstool-NG" => "Espressif",
        _ => "custom",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_mode_dispatch_policy() {
        // 1. strict llvm: fails on xtensa-esp-elf
        assert_eq!(
            plan_compiler_backend(
                "x86_64-unknown-linux-gnu",
                "x86_64-pc-windows-msvc",
                CompilerBackend::Llvm,
                false
            )
            .unwrap(),
            CompilerBackend::Llvm
        );
        assert!(
            plan_compiler_backend(
                "xtensa-esp-elf",
                "x86_64-unknown-linux-gnu",
                CompilerBackend::Llvm,
                false
            )
            .is_err()
        );

        // 2. strict gcc: fails on Windows -> x86_64-unknown-linux-gnu and macOS target
        assert_eq!(
            plan_compiler_backend(
                "aarch64-unknown-linux-gnu",
                "x86_64-pc-windows-msvc",
                CompilerBackend::Gcc,
                false
            )
            .unwrap(),
            CompilerBackend::Gcc
        );
        assert!(
            plan_compiler_backend(
                "x86_64-unknown-linux-gnu",
                "x86_64-pc-windows-msvc",
                CompilerBackend::Gcc,
                false
            )
            .is_err()
        );
        assert!(
            plan_compiler_backend(
                "aarch64-apple-darwin",
                "x86_64-unknown-linux-gnu",
                CompilerBackend::Gcc,
                false
            )
            .is_err()
        );

        // 3. llvm first, fallback gcc: xtensa-esp-elf falls back to Gcc
        assert_eq!(
            plan_compiler_backend(
                "xtensa-esp-elf",
                "x86_64-pc-windows-msvc",
                CompilerBackend::Llvm,
                true
            )
            .unwrap(),
            CompilerBackend::Gcc
        );

        // 4. gcc first, fallback llvm: Windows -> x86_64-unknown-linux-gnu & macOS target fall back to Llvm
        assert_eq!(
            plan_compiler_backend(
                "x86_64-unknown-linux-gnu",
                "x86_64-pc-windows-msvc",
                CompilerBackend::Gcc,
                true
            )
            .unwrap(),
            CompilerBackend::Llvm
        );
        assert_eq!(
            plan_compiler_backend(
                "aarch64-apple-darwin",
                "x86_64-unknown-linux-gnu",
                CompilerBackend::Gcc,
                true
            )
            .unwrap(),
            CompilerBackend::Llvm
        );
    }
}
