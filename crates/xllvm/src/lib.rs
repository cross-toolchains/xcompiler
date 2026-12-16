//! `xllvm` — Portable slim LLVM (`clang` + `lld` + binutils) manager for
//! zero-Docker cross-compilation.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xcompiler_core::{
    default_tool_cache_dir, download_to_file, extract_archive, fetch_text, format_status,
    host_triple, make_bytes_bar,
};

pub const DEFAULT_LLVM_VERSION: &str = "23.1.7";

const LLVM_SLIM_RELEASES_ATOM: &str = "https://github.com/cross-toolchains/llvm-slim/releases.atom";
const KERNEL_ORG_SHA256SUMS_URL: &str =
    "https://www.kernel.org/pub/tools/llvm/files/sha256sums.asc";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LlvmSource {
    /// Minimal portable builds from `cross-toolchains/llvm-slim`.
    Slim,
    /// Linux kernel official slim LLVM builds (`kernel.org/pub/tools/llvm/`).
    KernelOrg,
}

impl LlvmSource {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "slim" | "llvm-slim" => Ok(Self::Slim),
            "kernel" | "kernel-org" | "kernel.org" => Ok(Self::KernelOrg),
            other => Err(format!(
                "unknown LLVM source `{other}` (expected `slim` or `kernel-org`)"
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LlvmToolchain {
    pub root: PathBuf,
    pub clang: PathBuf,
    pub clangxx: PathBuf,
    pub lld: PathBuf,
    pub ar: Option<PathBuf>,
    pub ranlib: Option<PathBuf>,
    pub objcopy: Option<PathBuf>,
    pub version: String,
    pub managed: bool,
}

#[derive(Debug, Clone)]
pub struct InstallOptions {
    pub version: String,
    pub source: LlvmSource,
    pub cache_dir: PathBuf,
    pub verbose: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            version: DEFAULT_LLVM_VERSION.to_string(),
            source: LlvmSource::Slim,
            cache_dir: default_cache_dir(),
            verbose: false,
        }
    }
}

pub fn default_cache_dir() -> PathBuf {
    default_tool_cache_dir("xllvm")
}

fn kernel_org_arch(host: &str) -> Result<&'static str, String> {
    match host {
        "x86_64-unknown-linux-gnu" => Ok("x86_64"),
        "aarch64-unknown-linux-gnu" => Ok("aarch64"),
        other => Err(format!(
            "kernel.org/pub/tools/llvm only provides Linux x86_64/aarch64 hosts (current host: `{other}`)"
        )),
    }
}

/// Builds the download URL and archive filename for a given LLVM version, source, and host triple.
pub fn llvm_download_url(
    version: &str,
    source: LlvmSource,
    host: &str,
) -> Result<(String, String), String> {
    match source {
        LlvmSource::Slim => {
            let ext = if host.contains("windows") {
                "zip"
            } else {
                "tar.xz"
            };
            let filename = format!("llvm-slim-{version}-{host}.{ext}");
            let url = format!(
                "https://github.com/cross-toolchains/llvm-slim/releases/download/llvm-{version}/{filename}"
            );
            Ok((url, filename))
        }
        LlvmSource::KernelOrg => {
            let arch = kernel_org_arch(host)?;
            let filename = format!("llvm-{version}-{arch}.tar.xz");
            let url = format!("https://www.kernel.org/pub/tools/llvm/files/{filename}");
            Ok((url, filename))
        }
    }
}

/// Fetches the list of available LLVM versions (newest first) from `source` for `host`.
pub fn list_available_versions(source: LlvmSource, host: &str) -> Result<Vec<String>, String> {
    match source {
        LlvmSource::Slim => {
            let body = fetch_text(LLVM_SLIM_RELEASES_ATOM)?;
            Ok(parse_github_releases_atom(&body))
        }
        LlvmSource::KernelOrg => {
            let arch = kernel_org_arch(host)?;
            let body = fetch_text(KERNEL_ORG_SHA256SUMS_URL)?;
            Ok(parse_kernel_org_sha256sums(&body, arch))
        }
    }
}

fn parse_github_releases_atom(xml: &str) -> Vec<String> {
    const MARKER: &str = "/releases/tag/llvm-";
    let mut versions = Vec::new();
    let mut rest = xml;
    while let Some(pos) = rest.find(MARKER) {
        rest = &rest[pos + MARKER.len()..];
        let Some(end) = rest.find(['"', '\'', '<', ' ', '\r', '\n']) else {
            break;
        };
        let ver = &rest[..end];
        rest = &rest[end..];
        if !ver.is_empty() && !versions.iter().any(|v| v == ver) {
            versions.push(ver.to_string());
        }
    }
    versions
}

fn parse_kernel_org_sha256sums(body: &str, arch: &str) -> Vec<String> {
    let suffix = format!("-{arch}.tar.xz");
    let mut versions = Vec::new();
    for line in body.lines() {
        let mut parts = line.split_whitespace();
        let Some(_hash) = parts.next() else {
            continue;
        };
        let Some(filename) = parts.next() else {
            continue;
        };
        if let Some(ver) = filename
            .strip_prefix("llvm-")
            .and_then(|s| s.strip_suffix(&suffix))
            && !ver.is_empty()
            && !versions.iter().any(|v| v == ver)
        {
            versions.push(ver.to_string());
        }
    }
    versions.reverse();
    versions
}

/// Detects a healthy host LLVM installation that has BOTH `clang` and `lld`.
///
/// Automatically skips Apple Clang (`/usr/bin/clang`) on macOS since it does
/// not ship `lld` for cross-linking ELF/PE targets.
pub fn detect_host_llvm() -> Option<LlvmToolchain> {
    let mut candidate_dirs: Vec<PathBuf> = vec![
        PathBuf::from("/opt/homebrew/opt/llvm/bin"),
        PathBuf::from("/usr/local/opt/llvm/bin"),
        PathBuf::from(r"C:\Program Files\LLVM\bin"),
    ];
    if let Some(path_var) = env::var_os("PATH") {
        candidate_dirs.extend(env::split_paths(&path_var));
    }

    for dir in candidate_dirs {
        if let Some(tc) = inspect_bin_dir(&dir, false) {
            return Some(tc);
        }
    }
    None
}

/// Returns an already-installed managed LLVM toolchain in `cache_dir` if present.
pub fn find_managed_llvm(cache_dir: &Path, version: &str) -> Option<LlvmToolchain> {
    let bin_dir = cache_dir.join("toolchains").join(version).join("bin");
    inspect_bin_dir(&bin_dir, true)
}

/// Resolves a usable LLVM toolchain: prefers a healthy host LLVM unless `force_managed`
/// is true, otherwise falls back to (or installs) the managed `xllvm` toolchain.
pub fn resolve_or_install(
    opts: &InstallOptions,
    force_managed: bool,
) -> Result<LlvmToolchain, String> {
    if !force_managed && let Some(host_tc) = detect_host_llvm() {
        return Ok(host_tc);
    }
    if let Some(managed) = find_managed_llvm(&opts.cache_dir, &opts.version) {
        return Ok(managed);
    }
    install_llvm(opts)
}

/// Downloads and installs a portable slim LLVM toolchain into `<cache-dir>/toolchains/<version>`.
pub fn install_llvm(opts: &InstallOptions) -> Result<LlvmToolchain, String> {
    let host = host_triple()?;
    let (url, filename) = llvm_download_url(&opts.version, opts.source, host)?;

    let dl_dir = opts.cache_dir.join("dl");
    let archive_path = dl_dir.join(&filename);
    let install_dir = opts.cache_dir.join("toolchains").join(&opts.version);

    if let Some(existing) = inspect_bin_dir(&install_dir.join("bin"), true) {
        return Ok(existing);
    }

    let pb = if archive_path.is_file() {
        make_bytes_bar("LLVM", 0, "📦", "unpacking")
    } else {
        let bar = make_bytes_bar("LLVM", 0, "📥", "downloading");
        download_to_file(&url, &archive_path, &bar)?;
        bar.set_message(format_status("📦", "unpacking"));
        bar
    };

    if install_dir.exists() {
        fs::remove_dir_all(&install_dir)
            .map_err(|e| format!("failed cleaning {}: {e}", install_dir.display()))?;
    }
    extract_archive(&archive_path, &install_dir, 1, &pb)?;
    pb.finish_with_message(format_status("📦", "installed"));

    inspect_bin_dir(&install_dir.join("bin"), true).ok_or_else(|| {
        let bin_dir = install_dir.join("bin");
        let exe = if cfg!(windows) { ".exe" } else { "" };
        let clang = bin_dir.join(format!("clang{exe}"));
        let detail = if !clang.is_file() {
            format!("missing {}", clang.display())
        } else if find_lld_for(&bin_dir).is_none() {
            format!("missing lld/ld.lld in {}", bin_dir.display())
        } else {
            match Command::new(&clang).arg("--version").output() {
                Ok(out) => format!(
                    "clang --version exited {:?}: stdout=`{}` stderr=`{}`",
                    out.status.code(),
                    String::from_utf8_lossy(&out.stdout).trim(),
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
                Err(e) => format!("failed spawning {}: {e}", clang.display()),
            }
        };
        format!(
            "extracted archive at {} failed validation: {detail}",
            install_dir.display()
        )
    })
}

fn inspect_bin_dir(bin_dir: &Path, managed: bool) -> Option<LlvmToolchain> {
    let exe = if cfg!(windows) { ".exe" } else { "" };
    let clang = bin_dir.join(format!("clang{exe}"));
    if !clang.is_file() {
        return None;
    }

    // Find lld either alongside clang or in Homebrew's separate `lld` formula on macOS.
    let lld = find_lld_for(bin_dir)?;
    let version = probe_clang_version(&clang)?;
    // Skip Apple Clang which cannot cross-link ELF/PE targets.
    if !managed && version.contains("Apple clang") {
        return None;
    }

    let clangxx = {
        let p = bin_dir.join(format!("clang++{exe}"));
        if p.is_file() { p } else { clang.clone() }
    };
    let opt_tool = |name: &str| {
        let p = bin_dir.join(format!("{name}{exe}"));
        p.is_file().then_some(p)
    };
    let root = bin_dir.parent().unwrap_or(bin_dir).to_path_buf();

    Some(LlvmToolchain {
        root,
        clang,
        clangxx,
        lld,
        ar: opt_tool("llvm-ar"),
        ranlib: opt_tool("llvm-ranlib"),
        objcopy: opt_tool("llvm-objcopy"),
        version,
        managed,
    })
}

fn find_lld_for(bin_dir: &Path) -> Option<PathBuf> {
    let exe = if cfg!(windows) { ".exe" } else { "" };
    for name in ["ld.lld", "lld"] {
        let candidate = bin_dir.join(format!("{name}{exe}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    // Homebrew splits `lld` into `/opt/homebrew/opt/lld/bin`.
    for extra in ["/opt/homebrew/opt/lld/bin", "/usr/local/opt/lld/bin"] {
        let candidate = Path::new(extra).join(format!("ld.lld{exe}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn probe_clang_version(clang: &Path) -> Option<String> {
    let output = Command::new(clang).arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().next().map(|l| l.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_llvm_slim_urls_for_all_hosts() {
        let (url, file) =
            llvm_download_url("23.1.7", LlvmSource::Slim, "x86_64-unknown-linux-gnu").unwrap();
        assert_eq!(file, "llvm-slim-23.1.7-x86_64-unknown-linux-gnu.tar.xz");
        assert!(url.contains("/releases/download/llvm-23.1.7/"));

        let (win_url, win_file) =
            llvm_download_url("23.1.7", LlvmSource::Slim, "x86_64-pc-windows-msvc").unwrap();
        assert_eq!(win_file, "llvm-slim-23.1.7-x86_64-pc-windows-msvc.zip");
        assert!(win_url.ends_with(".zip"));
    }

    #[test]
    fn builds_kernel_org_urls_for_linux_only() {
        let (url, _) =
            llvm_download_url("23.1.7", LlvmSource::KernelOrg, "x86_64-unknown-linux-gnu").unwrap();
        assert_eq!(
            url,
            "https://www.kernel.org/pub/tools/llvm/files/llvm-23.1.7-x86_64.tar.xz"
        );
        let (arm_url, _) =
            llvm_download_url("23.1.7", LlvmSource::KernelOrg, "aarch64-unknown-linux-gnu")
                .unwrap();
        assert_eq!(
            arm_url,
            "https://www.kernel.org/pub/tools/llvm/files/llvm-23.1.7-aarch64.tar.xz"
        );
        assert!(
            llvm_download_url("23.1.7", LlvmSource::KernelOrg, "aarch64-apple-darwin").is_err()
        );
    }

    #[test]
    fn parses_github_releases_atom() {
        let atom = r#"
        <entry>
          <link rel="alternate" type="text/html" href="https://github.com/cross-toolchains/llvm-slim/releases/tag/llvm-23.1.8"/>
        </entry>
        <entry>
          <link rel="alternate" type="text/html" href="https://github.com/cross-toolchains/llvm-slim/releases/tag/llvm-23.1.7"/>
        </entry>
        <entry>
          <link rel="alternate" type="text/html" href="https://github.com/cross-toolchains/llvm-slim/releases/tag/v0.1.0"/>
        </entry>
        <entry>
          <link rel="alternate" type="text/html" href="https://github.com/cross-toolchains/llvm-slim/releases/tag/llvm-23.1.8"/>
        </entry>
        "#;
        assert_eq!(
            parse_github_releases_atom(atom),
            vec!["23.1.8".to_string(), "23.1.7".to_string()]
        );
    }

    #[test]
    fn parses_kernel_org_sha256sums() {
        let manifest = "\
-----BEGIN PGP SIGNED MESSAGE-----
Hash: SHA256

58c222af  llvm-11.1.0-aarch64.tar.gz
e5e0c909  llvm-11.1.0-x86_64.tar.xz
83915e78  llvm-11.1.0-aarch64.tar.xz
fb1a2d46  llvm-23.1.7-aarch64.tar.xz
2b55a30e  llvm-23.1.7-x86_64.tar.xz
-----BEGIN PGP SIGNATURE-----
";
        assert_eq!(
            parse_kernel_org_sha256sums(manifest, "x86_64"),
            vec!["23.1.7".to_string(), "11.1.0".to_string()]
        );
        assert_eq!(
            parse_kernel_org_sha256sums(manifest, "aarch64"),
            vec!["23.1.7".to_string(), "11.1.0".to_string()]
        );
    }
}
