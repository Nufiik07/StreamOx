# Contributing to StreamOx

Thank you for your interest in contributing to **StreamOx**!

## Core Engineering Principles
1. **100% Pure Native Rust**: Keep RAM and CPU usage minimal. Never introduce Electron, Chromium, CEF, Tauri, or heavy runtime dependencies.
2. **Modular Crate Boundaries**: Place shared models in `streamox-core`, overlay logic in `streamox-overlay`, media/encoding in `streamox-engine`, and UI strictly in `streamox-app`.
3. **Zero Warnings & Passing Tests**: Every pull request must compile with **0 compiler warnings** and pass all workspace unit tests.

## Development Workflow
```powershell
cargo fmt --all
cargo test --workspace
cargo build --release
```

## Contributor License & Ownership Terms
By submitting a pull request, patch, or asset to this repository, you certify and agree that:
1. Your contribution is your original work (or you have the legal right to submit it).
2. You license your contribution under **GNU AGPL-3.0-only** (matching the repository [`LICENSE`](LICENSE)) and grant **StreamOx Studio (Nufiiik)** a perpetual, worldwide, non-exclusive, royalty-free license to include, redistribute, and dual-license your contribution as part of StreamOx (including commercial dual-licensing per [`NOTICE`](NOTICE)).
3. You respect the brand and trademark rules in [`TRADEMARK.md`](TRADEMARK.md) and preserve all SPDX copyright headers.
