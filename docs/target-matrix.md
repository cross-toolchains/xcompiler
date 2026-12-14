# Target × Host Support Matrix

This document tracks exact compiler backend coverage across `xllvm` and `xgcc` on all 6 supported hosts, so you can choose or adjust the dispatch strategy in `xcompiler` / `xforge`.

You can also print the live matrix directly from the CLI at any time:

```sh
xcompiler matrix
```

---

## 1. 4-Mode Dispatch Policy

Both `xllvm` and `xgcc` are **strict** by themselves — neither silently switches backends.  
Fallback is controlled exclusively in the `xcompiler` dispatch layer via two orthogonal parameters (`backend`, `fallback`), with `fallback` defaulting to **`false`**:

| Mode | Rust (`ResolveOptions`) | CLI | Behavior | Typical Use Case |
| :--- | :--- | :--- | :--- | :--- |
| **Strict LLVM** *(default)* | `backend: Llvm, fallback: false` | `--backend llvm` | Use `xllvm`; fail if `xllvm` does not support the target | Reproducible LLVM-only builds |
| **Strict GCC** | `backend: Gcc, fallback: false` | `--backend gcc` | Use `xgcc`; fail if no prebuilt GCC exists for `(host, target)` | Strict GNU/GCC ABI or embedded builds |
| **LLVM first, fallback GCC** | `backend: Llvm, fallback: true` | `--backend llvm --fallback` | Prefer `xllvm`; fall back to `xgcc` when LLVM lacks the backend | Cross-building everything including `xtensa-esp-elf` (ESP32/S2/S3) |
| **GCC first, fallback LLVM** | `backend: Gcc, fallback: true` | `--backend gcc --fallback` | Prefer `xgcc`; fall back to `xllvm` when no prebuilt GCC exists on the current host | Linux cross-builds from Windows (`x86_64-unknown-linux-gnu`), macOS/iOS/Android targets |

### CLI Examples

```sh
# Strict GCC (fails on Windows -> x86_64-unknown-linux-gnu)
xcompiler resolve --target x86_64-unknown-linux-gnu --backend gcc

# GCC first, fallback LLVM (uses xgcc on Linux/macOS, falls back to xllvm on Windows)
xcompiler resolve --target x86_64-unknown-linux-gnu --backend gcc --fallback

# LLVM first, fallback GCC (routes xtensa-esp-elf to xgcc, everything else to xllvm)
xcompiler resolve --target xtensa-esp-elf --backend llvm --fallback
```

---

## 2. Support Matrix

**Columns:**
- **`xllvm (all 6 hosts)`**: `xllvm` ships portable `clang` + `lld` on all 6 hosts (`linux-x64`, `linux-arm64`, `darwin-arm64`, `darwin-x64`, `win-x64`, `win-arm64`), so it is a single column rather than 6 identical columns. Pair with the listed `xsysroot` crate (e.g. `xlinux`, `xmac`, `xwindows`) for OS headers & libraries.
- **`xgcc (<host>)`**: Prebuilt cross-**GCC** toolchains vary by host OS/arch, so each host has its own column showing which `xgcc` upstream provider is downloaded (`xPack`, `gnu-cross`, `musl-cross`, `messense`, `Arm`, `Espressif`).
- **`—`**: Not available for that backend on that host (fails in strict mode; routes to the other backend when `--fallback` is enabled).

> **Windows ARM64 (`win-arm64`)**: `xllvm` ships native `win-arm64` binaries; `xgcc` entries marked `*` use the `win32-x64` / `mingw-w64-x86_64` archive via Windows Prism x64 emulation.

### 2.1 OS Targets (LLVM-primary)

These targets are served by `xllvm` (`clang` + `lld`) paired with `xsysroot` (`xmac`, `xios`, `xdroid`, `xohos`, `xwindows`). No prebuilt `xgcc` exists.

| Target | `xllvm (all 6 hosts)` | `xgcc (all 6 hosts)` | Sysroot (`xsysroot`) |
| :--- | :---: | :---: | :--- |
| `aarch64-apple-darwin` / `x86_64-apple-darwin` | ✅ | — | `xmac` |
| `aarch64-apple-ios` / `*-apple-ios-sim` | ✅ | — | `xios` |
| `aarch64-linux-android` / `armv7-linux-androideabi` / `x86_64-linux-android` | ✅ | — | `xdroid` |
| `aarch64-unknown-linux-ohos` / `armv7-unknown-linux-ohos` / `x86_64-unknown-linux-ohos` | ✅ | — | `xohos` |
| `x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc` / `i686-pc-windows-msvc` | ✅ | — | `xwindows` |
| `x86_64-pc-windows-gnullvm` / `aarch64-pc-windows-gnullvm` | ✅ | — | `xwindows` (MinGW/UCRT) |
| `wasm32-unknown-unknown` / `wasm32-wasip1` / `wasm32-wasip2` | ✅ | — | Built-in `wasm-ld` |

### 2.2 Windows MinGW-w64 (`*-pc-windows-gnu`)

| Target | `xllvm (all 6 hosts)` | `xgcc (linux-x64)` | `xgcc (linux-arm64)` | `xgcc (darwin-arm64)` | `xgcc (darwin-x64)` | `xgcc (win-x64)` | `xgcc (win-arm64)` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `x86_64-pc-windows-gnu` | ✅ | xPack | xPack | xPack | xPack | xPack | xPack* |
| `i686-pc-windows-gnu` | ✅ | xPack | xPack | xPack | xPack | xPack | xPack* |
| `aarch64-pc-windows-gnu` | ✅ | — | — | — | — | — | — |

> *`xPack*` on `win-arm64` uses the `win32-x64` archive via Windows Prism emulation.  
> `aarch64-pc-windows-gnu` automated GCC download is pending upstream `xpack-dev-tools/mingw-w64-gcc-xpack#4`; in the meantime enable `--fallback` to use `xllvm` or target `aarch64-pc-windows-gnullvm`.

### 2.3 Linux GNU (`glibc`)

> On `xllvm`, pair with **`xlinux`** (supports arbitrary pinned `glibc` versions like `2.17` / `2.28` / `2.31` on all 6 hosts). Prebuilt `xgcc` archives bundle their own fixed glibc sysroot (and can also take `--sysroot` from `xlinux`).

| Target | `xllvm (all 6 hosts)` | `xgcc (linux-x64)` | `xgcc (linux-arm64)` | `xgcc (darwin-arm64)` | `xgcc (darwin-x64)` | `xgcc (win-x64)` | `xgcc (win-arm64)` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `x86_64-unknown-linux-gnu` | ✅ (+ `xlinux`) | gnu-cross | — | messense | messense | — | — |
| `i686-unknown-linux-gnu` | ✅ (+ `xlinux`) | gnu-cross | — | messense | messense | — | — |
| `aarch64-unknown-linux-gnu` | ✅ (+ `xlinux`) | gnu-cross | — | messense | messense | Arm | Arm* |
| `armv7-unknown-linux-gnueabihf` | ✅ (+ `xlinux`) | gnu-cross | Arm | messense | messense | Arm | Arm* |
| `arm-unknown-linux-gnueabi` | ✅ (+ `xlinux`) | gnu-cross | — | messense | messense | — | — |
| `arm-unknown-linux-gnueabihf` | ✅ (+ `xlinux`) | gnu-cross | Arm | messense | messense | Arm | Arm* |
| `riscv64-unknown-linux-gnu` | ✅ (+ `xlinux`) | gnu-cross | — | — | — | — | — |
| `loongarch64-unknown-linux-gnu` | ✅ (+ `xlinux`) | gnu-cross | — | — | — | — | — |
| `powerpc64le-unknown-linux-gnu` | ✅ (+ `xlinux`) | gnu-cross | — | — | — | — | — |
| `s390x-unknown-linux-gnu` | ✅ (+ `xlinux`) | gnu-cross | — | — | — | — | — |

### 2.4 Linux `musl`

| Target | `xllvm (all 6 hosts)` | `xgcc (linux-x64)` | `xgcc (linux-arm64)` | `xgcc (darwin-arm64)` | `xgcc (darwin-x64)` | `xgcc (win-x64)` | `xgcc (win-arm64)` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `x86_64-unknown-linux-musl` | ✅ (+ `xlinux`) | musl-cross | — | messense | messense | — | — |
| `i686-unknown-linux-musl` | ✅ (+ `xlinux`) | musl-cross | — | messense | messense | — | — |
| `aarch64-unknown-linux-musl` | ✅ (+ `xlinux`) | musl-cross | — | messense | messense | — | — |
| `armv7-unknown-linux-musleabihf` | ✅ (+ `xlinux`) | musl-cross | — | messense | messense | — | — |
| `arm-unknown-linux-musleabihf` | ✅ (+ `xlinux`) | musl-cross | — | messense | messense | — | — |
| `riscv64-unknown-linux-musl` | ✅ (+ `xlinux`) | musl-cross | — | — | — | — | — |
| `loongarch64-unknown-linux-musl` | ✅ (+ `xlinux`) | musl-cross | — | — | — | — | — |
| `powerpc64le-unknown-linux-musl` | ✅ (+ `xlinux`) | musl-cross | — | — | — | — | — |
| `s390x-unknown-linux-musl` | ✅ (+ `xlinux`) | musl-cross | — | — | — | — | — |

### 2.5 Embedded Bare-Metal

| Target | `xllvm (all 6 hosts)` | `xgcc (linux-x64)` | `xgcc (linux-arm64)` | `xgcc (darwin-arm64)` | `xgcc (darwin-x64)` | `xgcc (win-x64)` | `xgcc (win-arm64)` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `arm-none-eabi` | ✅ | xPack | xPack | xPack | xPack | xPack | xPack* |
| `aarch64-none-elf` | ✅ | xPack | xPack | xPack | xPack | xPack | xPack* |
| `riscv-none-elf` | ✅ | xPack | xPack | xPack | xPack | xPack | xPack* |
| `xtensa-esp-elf` | — | Espressif | Espressif | Espressif | Espressif | Espressif | Espressif* |

> Standard upstream LLVM (`llvm-slim`) does not ship the Xtensa backend, so `xtensa-esp-elf` (and Rust `xtensa-esp32*-none-elf` triples) require `xgcc` — either via `--backend gcc` or `--backend llvm --fallback`.

---

## 3. Upstream Providers & Pinned Versions

| Backend | Label | Upstream Repository / Source | Pinned Version | Scope |
| :--- | :--- | :--- | :--- | :--- |
| `xllvm` | `✅` | [`cross-toolchains/llvm-slim`](https://github.com/cross-toolchains/llvm-slim) / [`kernel.org/pub/tools/llvm`](https://www.kernel.org/pub/tools/llvm/) | `23.1.7` | All 6 hosts, all 11 `llvm-slim` backends |
| `xgcc` | `xPack` | [`xpack-dev-tools/mingw-w64-gcc-xpack`](https://github.com/xpack-dev-tools/mingw-w64-gcc-xpack) | `15.2.0-2` | `x86_64`/`i686` Windows MinGW-w64 |
| `xgcc` | `xPack` | [`xpack-dev-tools/arm-none-eabi-gcc-xpack`](https://github.com/xpack-dev-tools/arm-none-eabi-gcc-xpack) | `14.2.1-1.1` | `arm-none-eabi` |
| `xgcc` | `xPack` | [`xpack-dev-tools/aarch64-none-elf-gcc-xpack`](https://github.com/xpack-dev-tools/aarch64-none-elf-gcc-xpack) | `14.2.1-1.1` | `aarch64-none-elf` |
| `xgcc` | `xPack` | [`xpack-dev-tools/riscv-none-elf-gcc-xpack`](https://github.com/xpack-dev-tools/riscv-none-elf-gcc-xpack) | `14.2.0-3` | `riscv-none-elf` |
| `xgcc` | `gnu-cross` | [`cross-tools/gnu-cross`](https://github.com/cross-tools/gnu-cross) | `20261001` | Linux `x86_64` host → 10 Linux `glibc` targets |
| `xgcc` | `musl-cross` | [`cross-tools/musl-cross`](https://github.com/cross-tools/musl-cross) | `20261001` | Linux `x86_64` host → 9 Linux `musl` targets |
| `xgcc` | `messense` | [`messense/homebrew-macos-cross-toolchains`](https://github.com/messense/homebrew-macos-cross-toolchains) | `v15.2.0` | macOS `arm64`/`x64` hosts → 11 Linux `glibc`/`musl` targets |
| `xgcc` | `Arm` | [Arm GNU Toolchain](https://developer.arm.com/downloads/-/arm-gnu-toolchain-downloads) | `15.2.rel1` | Windows `x64`/`arm64` & Linux `arm64` hosts → ARM Linux `glibc` |
| `xgcc` | `Espressif` | [`espressif/crosstool-NG`](https://github.com/espressif/crosstool-NG) | `16.2.0_20261109` | All 6 hosts → `xtensa-esp-elf` |
