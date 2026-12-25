# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1](https://github.com/cross-toolchains/xcompiler/compare/v0.1.0...v0.1.1) - 2026-12-16

### Added

- *(xcompiler)* embed xllvm and xgcc as unified llvm/gcc subcommands
- *(cli)* switch to borderless tables, refine list layouts, and drop cli-table
- *(xcompiler)* align llvm_supports_target with 11 llvm-slim backends
- *(xcompiler,xgcc)* add Linux cross-GCC targets, 4-mode fallback policy, and target matrix
- gate CLI behind default cli feature and document library usage

### Other

- *(xcompiler)* format with cargo fmt
