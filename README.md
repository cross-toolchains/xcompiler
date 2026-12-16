<div align="center">

<h1>xcompiler</h1>

**Unified portable compiler manager (`xllvm` + `xgcc`) for zero-Docker cross-compilation.**

Pairs directly with [`xsysroot`](https://github.com/cross-toolchains/xsysroot) and [`xforge`](https://github.com/cross-toolchains/xforge) across Linux, macOS, and Windows.

</div>

---

## Crates

| Crate | Engine | Targets | Upstream |
| :--- | :--- | :--- | :--- |
| [`xllvm`](crates/xllvm/README.md) | **LLVM** (`clang` + `lld` + binutils) | Linux, Windows MSVC & gnullvm, macOS, iOS, Android, OpenHarmony, WebAssembly | [`cross-toolchains/llvm-slim`](https://github.com/cross-toolchains/llvm-slim)<br>[`kernel.org/pub/tools/llvm`](https://www.kernel.org/pub/tools/llvm/) |
| [`xgcc`](crates/xgcc/README.md) | **GCC** (cross) | Linux (`gnu` / `musl`), Windows MinGW (`*-pc-windows-gnu`), Embedded bare-metal (`arm-none-eabi`, `aarch64-none-elf`, `riscv-none-elf`, `xtensa-esp-elf`) | [`cross-tools/gnu-cross`](https://github.com/cross-tools/gnu-cross), [`cross-tools/musl-cross`](https://github.com/cross-tools/musl-cross)<br>[`messense/homebrew-macos-cross-toolchains`](https://github.com/messense/homebrew-macos-cross-toolchains)<br>[Arm GNU Toolchain](https://developer.arm.com/downloads/-/arm-gnu-toolchain-downloads)<br>[`xpack-dev-tools/*-gcc-xpack`](https://github.com/xpack-dev-tools)<br>[`espressif/crosstool-NG`](https://github.com/espressif/crosstool-NG) |
| `xcompiler` | Unified CLI + Lib | Re-exports `xllvm` & `xgcc` with 4-mode fallback dispatch (`ResolveOptions`) and `xcompiler matrix` | — |
| `xcompiler-core` | Shared Lib | Streaming HTTP, pure-Rust `.tar.xz`/`.tar.gz`/`.zip`, progress bars, table formatting | — |

See **[`docs/target-matrix.md`](docs/target-matrix.md)** for the full Target × Host support matrix and the 4-mode dispatch policy (`strict llvm`, `strict gcc`, `llvm first fallback gcc`, `gcc first fallback llvm`).

## 📦 Install

### From binary

```sh
cargo binstall xcompiler
```

### From tarball

Download a prebuilt archive from [Releases](https://github.com/cross-toolchains/xcompiler/releases), or extract directly:

```sh
curl -fsSL https://github.com/cross-toolchains/xcompiler/releases/latest/download/xcompiler-x86_64-unknown-linux-musl.tar.gz | tar -xz
```

### From source

```sh
cargo install xcompiler --locked
# or without --locked
cargo install xcompiler
```

## 🚀 Usage

```sh
# 1) Check host & managed compiler health (verifies clang + lld)
xcompiler doctor

# 2) Install portable slim LLVM (~26 MiB) and expose clang/lld in your shell
xcompiler llvm install 23.1.7
eval "$(xcompiler llvm env --managed)"
clang hello.c -o hello

# 3) Pair with xsysroot (xlinux / xdroid / xmac / xios / xohos) for cross-compilation
xlinux splat --target x86_64-unknown-linux-gnu --clang "$(xcompiler llvm path --managed)"
~/.cache/xlinux/splat/x86_64-unknown-linux-gnu.2.31/bin/x86_64-unknown-linux-gnu-clang hello.c -o hello_linux

# 4) Or use xgcc to cross-compile Linux / Windows MinGW / ARM bare-metal
xcompiler gcc install --target x86_64-pc-windows-gnu
"$(xcompiler gcc path --target x86_64-pc-windows-gnu)" hello.c -o hello.exe

# 5) Inspect the live Target x Host support matrix & test 4-mode fallback dispatch
xcompiler matrix
xcompiler resolve --target x86_64-unknown-linux-gnu --backend gcc --fallback
xcompiler resolve --target xtensa-esp-elf --backend llvm --fallback
```

### As a Rust library

```rust
use xcompiler::xllvm::{InstallOptions, resolve_or_install};

let llvm = resolve_or_install(&InstallOptions::default(), false)?;
println!("clang: {}", llvm.clang.display());
println!("lld:   {}", llvm.lld.display());
```

## 🦀 Library

```sh
cargo add xcompiler --no-default-features
```

```toml
[dependencies]
xcompiler = { version = "0.1", default-features = false }
```

```rust
use xcompiler::xllvm::{self, InstallOptions};

let tc = xllvm::install_llvm(&InstallOptions::default())?;
println!("clang: {}", tc.clang.display());
```

## License

Dual-licensed under `MIT OR Apache-2.0`.
