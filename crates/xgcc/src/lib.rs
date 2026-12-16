//! `xgcc` — Portable prebuilt cross-GCC toolchain manager for Linux (`gnu`/`musl`),
//! Windows MinGW-w64, and embedded bare-metal targets.

#[cfg(feature = "cli")]
pub mod cli;

use std::fs;
use std::path::{Path, PathBuf};

use xcompiler_core::{
    default_tool_cache_dir, download_to_file, extract_archive, format_status, host_triple,
    make_bytes_bar,
};

pub const CROSS_TOOLS_VERSION: &str = "20261001";
pub const MESSENSE_VERSION: &str = "15.2.0";
pub const ARM_GNU_TOOLCHAIN_VERSION: &str = "15.2.rel1";

/// Canonical host triples used when rendering the full support matrix.
pub const KNOWN_HOSTS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "aarch64-pc-windows-msvc",
];

#[derive(Debug, Clone, Copy)]
pub struct GccTargetSpec {
    pub target: &'static str,
    pub tool_prefix: &'static str,
    pub provider: &'static str,
    pub version: &'static str,
    pub description: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedGccDownload {
    pub provider: &'static str,
    pub version: &'static str,
    pub tool_prefix: &'static str,
    pub url: String,
    pub filename: String,
}

pub const SUPPORTED_TARGETS: &[GccTargetSpec] = &[
    // --- Windows MinGW-w64 ---
    GccTargetSpec {
        target: "x86_64-pc-windows-gnu",
        tool_prefix: "x86_64-w64-mingw32",
        provider: "xpack-dev-tools/mingw-w64-gcc-xpack",
        version: "15.2.0-2",
        description: "Windows x86_64 MinGW-w64 GCC (Linux/macOS/Windows hosts)",
    },
    GccTargetSpec {
        target: "i686-pc-windows-gnu",
        tool_prefix: "i686-w64-mingw32",
        provider: "xpack-dev-tools/mingw-w64-gcc-xpack",
        version: "15.2.0-2",
        description: "Windows x86 (32-bit) MinGW-w64 GCC (Linux/macOS/Windows hosts)",
    },
    GccTargetSpec {
        target: "aarch64-pc-windows-gnu",
        tool_prefix: "aarch64-w64-mingw32",
        provider: "arm/gnu-toolchain-for-windows-on-arm64",
        version: "2026.11.21",
        description: "Windows ARM64 MinGW-w64 GCC (upstream experimental)",
    },
    // --- Linux GNU (glibc) ---
    GccTargetSpec {
        target: "x86_64-unknown-linux-gnu",
        tool_prefix: "x86_64-unknown-linux-gnu",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux x86_64 glibc GCC (Linux x64 / macOS hosts)",
    },
    GccTargetSpec {
        target: "i686-unknown-linux-gnu",
        tool_prefix: "i686-unknown-linux-gnu",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux i686 glibc GCC (Linux x64 / macOS hosts)",
    },
    GccTargetSpec {
        target: "aarch64-unknown-linux-gnu",
        tool_prefix: "aarch64-unknown-linux-gnu",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux ARM64 glibc GCC (Linux x64 / macOS / Windows hosts)",
    },
    GccTargetSpec {
        target: "armv7-unknown-linux-gnueabihf",
        tool_prefix: "armv7-unknown-linux-gnueabihf",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux ARMv7 hard-float glibc GCC (Linux / macOS / Windows hosts)",
    },
    GccTargetSpec {
        target: "arm-unknown-linux-gnueabi",
        tool_prefix: "arm-unknown-linux-gnueabi",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux ARM soft-float glibc GCC (Linux x64 / macOS hosts)",
    },
    GccTargetSpec {
        target: "arm-unknown-linux-gnueabihf",
        tool_prefix: "arm-unknown-linux-gnueabihf",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux ARM hard-float glibc GCC (Linux / macOS / Windows hosts)",
    },
    GccTargetSpec {
        target: "riscv64-unknown-linux-gnu",
        tool_prefix: "riscv64-unknown-linux-gnu",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux RISC-V 64-bit glibc GCC (Linux x64 host)",
    },
    GccTargetSpec {
        target: "loongarch64-unknown-linux-gnu",
        tool_prefix: "loongarch64-unknown-linux-gnu",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux LoongArch64 glibc GCC (Linux x64 host)",
    },
    GccTargetSpec {
        target: "powerpc64le-unknown-linux-gnu",
        tool_prefix: "powerpc64le-unknown-linux-gnu",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux PowerPC64LE glibc GCC (Linux x64 host)",
    },
    GccTargetSpec {
        target: "s390x-unknown-linux-gnu",
        tool_prefix: "s390x-ibm-linux-gnu",
        provider: "cross-tools/gnu-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux s390x glibc GCC (Linux x64 host)",
    },
    // --- Linux musl ---
    GccTargetSpec {
        target: "x86_64-unknown-linux-musl",
        tool_prefix: "x86_64-unknown-linux-musl",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux x86_64 musl GCC (Linux x64 / macOS hosts)",
    },
    GccTargetSpec {
        target: "i686-unknown-linux-musl",
        tool_prefix: "i686-unknown-linux-musl",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux i686 musl GCC (Linux x64 / macOS hosts)",
    },
    GccTargetSpec {
        target: "aarch64-unknown-linux-musl",
        tool_prefix: "aarch64-unknown-linux-musl",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux ARM64 musl GCC (Linux x64 / macOS hosts)",
    },
    GccTargetSpec {
        target: "armv7-unknown-linux-musleabihf",
        tool_prefix: "armv7-unknown-linux-musleabihf",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux ARMv7 hard-float musl GCC (Linux x64 / macOS hosts)",
    },
    GccTargetSpec {
        target: "arm-unknown-linux-musleabihf",
        tool_prefix: "arm-unknown-linux-musleabihf",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux ARM hard-float musl GCC (Linux x64 / macOS hosts)",
    },
    GccTargetSpec {
        target: "riscv64-unknown-linux-musl",
        tool_prefix: "riscv64-unknown-linux-musl",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux RISC-V 64-bit musl GCC (Linux x64 host)",
    },
    GccTargetSpec {
        target: "loongarch64-unknown-linux-musl",
        tool_prefix: "loongarch64-unknown-linux-musl",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux LoongArch64 musl GCC (Linux x64 host)",
    },
    GccTargetSpec {
        target: "powerpc64le-unknown-linux-musl",
        tool_prefix: "powerpc64le-unknown-linux-musl",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux PowerPC64LE musl GCC (Linux x64 host)",
    },
    GccTargetSpec {
        target: "s390x-unknown-linux-musl",
        tool_prefix: "s390x-ibm-linux-musl",
        provider: "cross-tools/musl-cross",
        version: CROSS_TOOLS_VERSION,
        description: "Linux s390x musl GCC (Linux x64 host)",
    },
    // --- Embedded bare-metal ---
    GccTargetSpec {
        target: "arm-none-eabi",
        tool_prefix: "arm-none-eabi",
        provider: "xpack-dev-tools/arm-none-eabi-gcc-xpack",
        version: "14.2.1-1.1",
        description: "ARM32 Cortex-M/R bare-metal GCC (Linux/macOS/Windows hosts)",
    },
    GccTargetSpec {
        target: "aarch64-none-elf",
        tool_prefix: "aarch64-none-elf",
        provider: "xpack-dev-tools/aarch64-none-elf-gcc-xpack",
        version: "14.2.1-1.1",
        description: "ARM64 bare-metal GCC (Linux/macOS/Windows hosts)",
    },
    GccTargetSpec {
        target: "riscv-none-elf",
        tool_prefix: "riscv-none-elf",
        provider: "xpack-dev-tools/riscv-none-elf-gcc-xpack",
        version: "14.2.0-3",
        description: "RISC-V bare-metal GCC (Linux/macOS/Windows hosts)",
    },
    GccTargetSpec {
        target: "xtensa-esp-elf",
        tool_prefix: "xtensa-esp-elf",
        provider: "espressif/crosstool-NG",
        version: "16.2.0_20261109",
        description: "Espressif ESP32/S2/S3 Xtensa GCC (Linux/macOS/Windows hosts)",
    },
];

#[derive(Debug, Clone)]
pub struct GccToolchain {
    pub root: PathBuf,
    pub gcc: PathBuf,
    pub gxx: PathBuf,
    pub ar: PathBuf,
    pub ranlib: Option<PathBuf>,
    pub objcopy: Option<PathBuf>,
    pub objdump: Option<PathBuf>,
    pub strip: Option<PathBuf>,
    pub size: Option<PathBuf>,
    pub target: String,
    pub version: String,
}

pub fn default_cache_dir() -> PathBuf {
    default_tool_cache_dir("xgcc")
}

/// Resolves a target string (Rust, LLVM, GNU, or Zig triple) into a supported [`GccTargetSpec`].
///
/// Uses [`xtarget::Target`] normalization so Rust bare-metal, Linux, and MinGW triples such as
/// `thumbv7em-none-eabi`, `riscv32imac-unknown-none-elf`, `aarch64-unknown-none`,
/// `riscv64gc-unknown-linux-gnu`, `aarch64-none-linux-gnu`, or `x86_64-w64-mingw32`
/// automatically route to their corresponding GCC toolchain.
pub fn find_spec(target: &str) -> Result<GccTargetSpec, String> {
    if let Some(spec) = SUPPORTED_TARGETS
        .iter()
        .copied()
        .find(|s| s.target == target || s.tool_prefix == target)
    {
        return Ok(spec);
    }

    // Arm GNU Toolchain Linux triple aliases
    let alias_target = match target {
        "aarch64-none-linux-gnu" => Some("aarch64-unknown-linux-gnu"),
        "arm-none-linux-gnueabihf" => Some("arm-unknown-linux-gnueabihf"),
        "riscv64gc-unknown-linux-gnu" => Some("riscv64-unknown-linux-gnu"),
        "riscv64gc-unknown-linux-musl" => Some("riscv64-unknown-linux-musl"),
        _ => None,
    };
    if let Some(canonical) = alias_target
        && let Some(spec) = SUPPORTED_TARGETS
            .iter()
            .copied()
            .find(|s| s.target == canonical)
    {
        return Ok(spec);
    }

    if let Ok(parsed) = xtarget::Target::parse_loose(target) {
        if parsed.rust_cfg().arch == "xtensa"
            && let Some(spec) = SUPPORTED_TARGETS
                .iter()
                .copied()
                .find(|s| s.target == "xtensa-esp-elf")
        {
            return Ok(spec);
        }
        if let Some(gnu) = parsed.gnu_triple()
            && let Some(spec) = SUPPORTED_TARGETS
                .iter()
                .copied()
                .find(|s| s.tool_prefix == gnu || s.target == parsed.as_str())
        {
            return Ok(spec);
        }
    }

    let names: Vec<_> = SUPPORTED_TARGETS.iter().map(|s| s.target).collect();
    Err(format!(
        "unsupported xgcc target `{target}` (supported: {})",
        names.join(", ")
    ))
}

fn xpack_host_tag(host: &str) -> Result<(&'static str, &'static str), String> {
    match host {
        "x86_64-unknown-linux-gnu" => Ok(("linux-x64", "tar.gz")),
        "aarch64-unknown-linux-gnu" => Ok(("linux-arm64", "tar.gz")),
        "aarch64-apple-darwin" => Ok(("darwin-arm64", "tar.gz")),
        "x86_64-apple-darwin" => Ok(("darwin-x64", "tar.gz")),
        // Windows ARM64 runs x64 xPack toolchains transparently via Prism emulation.
        "x86_64-pc-windows-msvc" | "aarch64-pc-windows-msvc" => Ok(("win32-x64", "zip")),
        other => Err(format!("no xPack prebuilt archive for host `{other}`")),
    }
}

fn espressif_host_tag(host: &str) -> Result<(&'static str, &'static str), String> {
    match host {
        "x86_64-unknown-linux-gnu" => Ok(("x86_64-linux-gnu", "tar.gz")),
        "aarch64-unknown-linux-gnu" => Ok(("aarch64-linux-gnu", "tar.gz")),
        "aarch64-apple-darwin" => Ok(("aarch64-apple-darwin", "tar.gz")),
        "x86_64-apple-darwin" => Ok(("x86_64-apple-darwin", "tar.gz")),
        "x86_64-pc-windows-msvc" => Ok(("x86_64-w64-mingw32", "zip")),
        "aarch64-pc-windows-msvc" => Ok(("aarch64-w64-mingw32", "zip")),
        other => Err(format!("no Espressif prebuilt archive for host `{other}`")),
    }
}

fn messense_supports_target(target: &str) -> bool {
    matches!(
        target,
        "x86_64-unknown-linux-gnu"
            | "x86_64-unknown-linux-musl"
            | "i686-unknown-linux-gnu"
            | "i686-unknown-linux-musl"
            | "aarch64-unknown-linux-gnu"
            | "aarch64-unknown-linux-musl"
            | "armv7-unknown-linux-gnueabihf"
            | "armv7-unknown-linux-musleabihf"
            | "arm-unknown-linux-gnueabi"
            | "arm-unknown-linux-gnueabihf"
            | "arm-unknown-linux-musleabihf"
    )
}

fn arm_gnu_linux_prefix(target: &str) -> Option<&'static str> {
    match target {
        "aarch64-unknown-linux-gnu" => Some("aarch64-none-linux-gnu"),
        "armv7-unknown-linux-gnueabihf" | "arm-unknown-linux-gnueabihf" => {
            Some("arm-none-linux-gnueabihf")
        }
        _ => None,
    }
}

fn resolve_linux_cross_download(
    spec: GccTargetSpec,
    host: &str,
) -> Result<ResolvedGccDownload, String> {
    match host {
        "x86_64-unknown-linux-gnu" => {
            let repo = spec.provider;
            let filename = format!("{}.tar.xz", spec.tool_prefix);
            let url = format!(
                "https://github.com/{repo}/releases/download/{CROSS_TOOLS_VERSION}/{filename}"
            );
            Ok(ResolvedGccDownload {
                provider: repo,
                version: CROSS_TOOLS_VERSION,
                tool_prefix: spec.tool_prefix,
                url,
                filename,
            })
        }
        "aarch64-apple-darwin" | "x86_64-apple-darwin" => {
            if !messense_supports_target(spec.target) {
                return Err(format!(
                    "no prebuilt GCC archive for `{}` on host `{host}`",
                    spec.target
                ));
            }
            let mac_host = if host.starts_with("aarch64") {
                "aarch64-darwin"
            } else {
                "x86_64-darwin"
            };
            let filename = format!("{}-{mac_host}.tar.gz", spec.target);
            let url = format!(
                "https://github.com/messense/homebrew-macos-cross-toolchains/releases/download/v{MESSENSE_VERSION}/{filename}"
            );
            Ok(ResolvedGccDownload {
                provider: "messense/homebrew-macos-cross-toolchains",
                version: MESSENSE_VERSION,
                tool_prefix: spec.tool_prefix,
                url,
                filename,
            })
        }
        "x86_64-pc-windows-msvc" | "aarch64-pc-windows-msvc" => {
            let Some(arm_prefix) = arm_gnu_linux_prefix(spec.target) else {
                return Err(format!(
                    "no prebuilt GCC archive for `{}` on host `{host}`",
                    spec.target
                ));
            };
            // Windows ARM64 runs x64 MinGW host binaries transparently via Prism emulation.
            let filename = format!(
                "arm-gnu-toolchain-{ARM_GNU_TOOLCHAIN_VERSION}-mingw-w64-x86_64-{arm_prefix}.zip"
            );
            let url = format!(
                "https://developer.arm.com/-/media/Files/downloads/gnu/{ARM_GNU_TOOLCHAIN_VERSION}/binrel/{filename}"
            );
            Ok(ResolvedGccDownload {
                provider: "Arm GNU Toolchain",
                version: ARM_GNU_TOOLCHAIN_VERSION,
                tool_prefix: arm_prefix,
                url,
                filename,
            })
        }
        "aarch64-unknown-linux-gnu" => {
            // Arm official provides aarch64 Linux host -> 32-bit arm-none-linux-gnueabihf.
            let Some(arm_prefix) = arm_gnu_linux_prefix(spec.target) else {
                return Err(format!(
                    "no prebuilt GCC archive for `{}` on host `{host}`",
                    spec.target
                ));
            };
            if arm_prefix != "arm-none-linux-gnueabihf" {
                return Err(format!(
                    "no prebuilt GCC archive for `{}` on host `{host}`",
                    spec.target
                ));
            }
            let filename = format!(
                "arm-gnu-toolchain-{ARM_GNU_TOOLCHAIN_VERSION}-aarch64-{arm_prefix}.tar.xz"
            );
            let url = format!(
                "https://developer.arm.com/-/media/Files/downloads/gnu/{ARM_GNU_TOOLCHAIN_VERSION}/binrel/{filename}"
            );
            Ok(ResolvedGccDownload {
                provider: "Arm GNU Toolchain",
                version: ARM_GNU_TOOLCHAIN_VERSION,
                tool_prefix: arm_prefix,
                url,
                filename,
            })
        }
        other => Err(format!(
            "no prebuilt GCC archive for `{}` on host `{other}`",
            spec.target
        )),
    }
}

/// Resolves the exact upstream provider, version, binary prefix, and download URL for `(spec, host)`.
///
/// Strict: never silently falls back to LLVM. Callers wanting fallback should use `xcompiler`.
pub fn resolve_gcc_download(
    spec: GccTargetSpec,
    host: &str,
) -> Result<ResolvedGccDownload, String> {
    if spec.provider.starts_with("xpack-dev-tools/") {
        let (xpack_host, ext) = xpack_host_tag(host)?;
        let repo = spec.provider;
        let slug = repo
            .strip_prefix("xpack-dev-tools/")
            .unwrap_or(repo)
            .strip_suffix("-xpack")
            .unwrap_or(repo);
        let filename = format!("xpack-{slug}-{}-{xpack_host}.{ext}", spec.version);
        let url = format!(
            "https://github.com/{repo}/releases/download/v{}/{filename}",
            spec.version
        );
        Ok(ResolvedGccDownload {
            provider: spec.provider,
            version: spec.version,
            tool_prefix: spec.tool_prefix,
            url,
            filename,
        })
    } else if spec.provider == "espressif/crosstool-NG" {
        let (esp_host, ext) = espressif_host_tag(host)?;
        let filename = format!("{}-{}-{esp_host}.{ext}", spec.tool_prefix, spec.version);
        let url = format!(
            "https://github.com/espressif/crosstool-NG/releases/download/esp-{}/{filename}",
            spec.version
        );
        Ok(ResolvedGccDownload {
            provider: spec.provider,
            version: spec.version,
            tool_prefix: spec.tool_prefix,
            url,
            filename,
        })
    } else if spec.provider == "cross-tools/gnu-cross" || spec.provider == "cross-tools/musl-cross"
    {
        resolve_linux_cross_download(spec, host)
    } else {
        Err(format!(
            "automated URL template for `{}` is not yet configured; check https://github.com/{}/releases",
            spec.target, spec.provider
        ))
    }
}

/// Builds the upstream download URL and filename for an `xgcc` target on `host`.
pub fn gcc_download_url(spec: GccTargetSpec, host: &str) -> Result<(String, String), String> {
    let dl = resolve_gcc_download(spec, host)?;
    Ok((dl.url, dl.filename))
}

fn find_gcc_with_prefix(
    root: &Path,
    prefix: &str,
    target: &str,
    version: &str,
) -> Option<GccToolchain> {
    let bin = root.join("bin");
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let gcc = bin.join(format!("{prefix}-gcc{exe}"));
    if !gcc.is_file() {
        return None;
    }
    let gxx = bin.join(format!("{prefix}-g++{exe}"));
    let ar = bin.join(format!("{prefix}-ar{exe}"));
    let opt_tool = |name: &str| {
        let p = bin.join(format!("{prefix}-{name}{exe}"));
        p.is_file().then_some(p)
    };
    Some(GccToolchain {
        root: root.to_path_buf(),
        gcc,
        gxx,
        ar,
        ranlib: opt_tool("ranlib"),
        objcopy: opt_tool("objcopy"),
        objdump: opt_tool("objdump"),
        strip: opt_tool("strip"),
        size: opt_tool("size"),
        target: target.to_string(),
        version: version.to_string(),
    })
}

pub fn find_installed_gcc(cache_dir: &Path, spec: GccTargetSpec) -> Option<GccToolchain> {
    let root = cache_dir.join("toolchains").join(spec.target);
    if let Some(tc) = find_gcc_with_prefix(&root, spec.tool_prefix, spec.target, spec.version) {
        return Some(tc);
    }
    if let Some(arm_prefix) = arm_gnu_linux_prefix(spec.target)
        && arm_prefix != spec.tool_prefix
        && let Some(tc) =
            find_gcc_with_prefix(&root, arm_prefix, spec.target, ARM_GNU_TOOLCHAIN_VERSION)
    {
        return Some(tc);
    }
    None
}

pub fn install_gcc(target: &str, cache_dir: &Path) -> Result<GccToolchain, String> {
    let spec = find_spec(target)?;
    if let Some(existing) = find_installed_gcc(cache_dir, spec) {
        return Ok(existing);
    }

    let host = host_triple()?;
    let dl = resolve_gcc_download(spec, host)?;
    let dl_dir = cache_dir.join("dl");
    let archive_path = dl_dir.join(&dl.filename);
    let install_dir = cache_dir.join("toolchains").join(spec.target);

    let pb = if archive_path.is_file() {
        make_bytes_bar("GCC", 0, "📦", "unpacking")
    } else {
        let bar = make_bytes_bar("GCC", 0, "📥", "downloading");
        download_to_file(&dl.url, &archive_path, &bar)?;
        bar.set_message(format_status("📦", "unpacking"));
        bar
    };

    if install_dir.exists() {
        fs::remove_dir_all(&install_dir)
            .map_err(|e| format!("failed cleaning {}: {e}", install_dir.display()))?;
    }
    extract_archive(&archive_path, &install_dir, 1, &pb)?;
    pb.finish_with_message(format_status("📦", "installed"));

    find_gcc_with_prefix(&install_dir, dl.tool_prefix, spec.target, dl.version)
        .or_else(|| find_installed_gcc(cache_dir, spec))
        .ok_or_else(|| {
            format!(
                "extracted archive at {} did not contain {}-gcc under bin/",
                install_dir.display(),
                dl.tool_prefix
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_xpack_mingw_and_embedded_urls() {
        let mingw = find_spec("x86_64-pc-windows-gnu").unwrap();
        let (url, file) = gcc_download_url(mingw, "aarch64-apple-darwin").unwrap();
        assert_eq!(file, "xpack-mingw-w64-gcc-15.2.0-2-darwin-arm64.tar.gz");
        assert!(url.contains("xpack-dev-tools/mingw-w64-gcc-xpack/releases/download/v15.2.0-2/"));

        let arm = find_spec("arm-none-eabi").unwrap();
        let (arm_url, arm_file) = gcc_download_url(arm, "x86_64-pc-windows-msvc").unwrap();
        assert_eq!(arm_file, "xpack-arm-none-eabi-gcc-14.2.1-1.1-win32-x64.zip");
        assert!(arm_url.ends_with(".zip"));

        // Windows ARM64 host falls back to win32-x64 xPack archive
        let (_, win_arm64_file) = gcc_download_url(arm, "aarch64-pc-windows-msvc").unwrap();
        assert_eq!(
            win_arm64_file,
            "xpack-arm-none-eabi-gcc-14.2.1-1.1-win32-x64.zip"
        );
    }

    #[test]
    fn builds_linux_cross_urls_across_three_providers() {
        // 1. Linux x64 host -> cross-tools/gnu-cross & musl-cross
        let aarch64_gnu = find_spec("aarch64-unknown-linux-gnu").unwrap();
        let dl = resolve_gcc_download(aarch64_gnu, "x86_64-unknown-linux-gnu").unwrap();
        assert_eq!(dl.provider, "cross-tools/gnu-cross");
        assert_eq!(dl.filename, "aarch64-unknown-linux-gnu.tar.xz");
        assert!(
            dl.url
                .contains("cross-tools/gnu-cross/releases/download/20261001/")
        );

        let riscv_musl = find_spec("riscv64gc-unknown-linux-musl").unwrap();
        let dl = resolve_gcc_download(riscv_musl, "x86_64-unknown-linux-gnu").unwrap();
        assert_eq!(dl.provider, "cross-tools/musl-cross");
        assert_eq!(dl.filename, "riscv64-unknown-linux-musl.tar.xz");

        let s390x = find_spec("s390x-unknown-linux-gnu").unwrap();
        let dl = resolve_gcc_download(s390x, "x86_64-unknown-linux-gnu").unwrap();
        assert_eq!(dl.filename, "s390x-ibm-linux-gnu.tar.xz");

        // 2. macOS hosts -> messense/homebrew-macos-cross-toolchains
        let dl = resolve_gcc_download(aarch64_gnu, "aarch64-apple-darwin").unwrap();
        assert_eq!(dl.provider, "messense/homebrew-macos-cross-toolchains");
        assert_eq!(
            dl.filename,
            "aarch64-unknown-linux-gnu-aarch64-darwin.tar.gz"
        );
        assert!(dl.url.contains("releases/download/v15.2.0/"));

        let x64_musl = find_spec("x86_64-unknown-linux-musl").unwrap();
        let dl = resolve_gcc_download(x64_musl, "x86_64-apple-darwin").unwrap();
        assert_eq!(
            dl.filename,
            "x86_64-unknown-linux-musl-x86_64-darwin.tar.gz"
        );

        // riscv64 is not published by messense -> strict Err on macOS
        assert!(resolve_gcc_download(riscv_musl, "aarch64-apple-darwin").is_err());

        // 3. Windows & Linux ARM64 hosts -> Arm GNU Toolchain (ARM Linux only)
        let dl = resolve_gcc_download(aarch64_gnu, "x86_64-pc-windows-msvc").unwrap();
        assert_eq!(dl.provider, "Arm GNU Toolchain");
        assert_eq!(dl.tool_prefix, "aarch64-none-linux-gnu");
        assert_eq!(
            dl.filename,
            "arm-gnu-toolchain-15.2.rel1-mingw-w64-x86_64-aarch64-none-linux-gnu.zip"
        );

        let armv7_hf = find_spec("armv7-unknown-linux-gnueabihf").unwrap();
        let dl = resolve_gcc_download(armv7_hf, "aarch64-unknown-linux-gnu").unwrap();
        assert_eq!(dl.provider, "Arm GNU Toolchain");
        assert_eq!(dl.tool_prefix, "arm-none-linux-gnueabihf");
        assert_eq!(
            dl.filename,
            "arm-gnu-toolchain-15.2.rel1-aarch64-arm-none-linux-gnueabihf.tar.xz"
        );

        // Non-ARM Linux on Windows -> strict Err (no silent fallback in xgcc)
        assert!(resolve_gcc_download(x64_musl, "x86_64-pc-windows-msvc").is_err());
    }

    #[test]
    fn routes_rust_and_gnu_triples_via_xtarget() {
        assert_eq!(
            find_spec("thumbv7em-none-eabi").unwrap().tool_prefix,
            "arm-none-eabi"
        );
        assert_eq!(
            find_spec("thumbv6m-none-eabi").unwrap().tool_prefix,
            "arm-none-eabi"
        );
        assert_eq!(
            find_spec("riscv32imac-unknown-none-elf")
                .unwrap()
                .tool_prefix,
            "riscv-none-elf"
        );
        assert_eq!(
            find_spec("riscv64gc-unknown-none-elf").unwrap().tool_prefix,
            "riscv-none-elf"
        );
        assert_eq!(
            find_spec("aarch64-unknown-none").unwrap().tool_prefix,
            "aarch64-none-elf"
        );
        assert_eq!(
            find_spec("x86_64-w64-mingw32").unwrap().target,
            "x86_64-pc-windows-gnu"
        );
        assert_eq!(
            find_spec("i686-w64-mingw32").unwrap().target,
            "i686-pc-windows-gnu"
        );
        assert_eq!(
            find_spec("i686-pc-windows-gnu").unwrap().tool_prefix,
            "i686-w64-mingw32"
        );
        assert_eq!(
            find_spec("aarch64-w64-mingw32").unwrap().target,
            "aarch64-pc-windows-gnu"
        );
        assert_eq!(
            find_spec("xtensa-esp32-none-elf").unwrap().tool_prefix,
            "xtensa-esp-elf"
        );
        assert_eq!(
            find_spec("xtensa-esp32s3-espidf").unwrap().tool_prefix,
            "xtensa-esp-elf"
        );
        assert_eq!(
            find_spec("aarch64-none-linux-gnu").unwrap().target,
            "aarch64-unknown-linux-gnu"
        );
        let esp = find_spec("xtensa-esp-elf").unwrap();
        let (esp_url, esp_file) = gcc_download_url(esp, "aarch64-pc-windows-msvc").unwrap();
        assert_eq!(
            esp_file,
            "xtensa-esp-elf-16.2.0_20261109-aarch64-w64-mingw32.zip"
        );
        assert!(esp_url.contains("espressif/crosstool-NG/releases/download/esp-16.2.0_20261109/"));
    }
}
