# Development

## Prerequisites

Install Rust `stable` through `rustup`. This repo does not commit `rust-toolchain.toml` because GPUI tracks `stable`.

- **macOS:** Install Xcode Command Line Tools and keep `~/.cargo/bin` ahead of Homebrew on `PATH`. `gpui-pre-platform` uses `runtime_shaders`, so full Xcode is not required.
- **Linux:** Install the GPUI system libraries listed in `GPUI_LINUX_DEPS` in `.github/workflows/ci.yml`.

## Commands

```bash
cargo run -- demo.md
cargo run -- --dark demo.md
cargo test
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features gdp -- -D warnings
cargo build --profile dist
./install.sh --local
```

Run off-screen UI and screenshot checks with `fastgpui` (`gdp` feature, omitted from default and `dist` builds):

```python
from fastgpui import GDP
with GDP.launch('~/aai-ws/rustymd', 'demo.md') as app:
    app.screenshot()
```

## Build profiles

`test` inherits `release` for fast test execution and sets `debug-assertions = true` because GPUI only records `debug_selector` bounds (`VisualTestContext::debug_bounds`) with debug assertions enabled. `release` disables LTO (`codegen-units = 16`) with incremental compilation enabled on `rustymd` for fast local rebuilds while keeping dependency crates cacheable in `sccache`. `dist` enables full LTO (`codegen-units = 1`), strips symbols, aborts on panic, and disables incremental compilation for release binaries.

Never commit a `Cargo.lock` generated inside `~/aai-ws` while workspace `[patch.crates-io]` overrides are active. `.gitignore` ignores `Cargo.lock`.

## Layout

`src/lib.rs` holds the read-only GPUI viewer (`Viewer`), theme initialization, cross-reference baking, and relative image resolution. `src/highlight.rs` maps `lumis` syntax tokens to GPUI `HighlightStyle` spans. `src/main.rs` parses CLI arguments (`--dark`, `--light`, file paths), configures keybindings, handles macOS Finder `file://` URLs, and serves optional `fastgpui` (`gdp`) commands. `demo.md` exercises all supported rendering features. Integration tests live in `tests/`.

## Release

1. Run `cargo test`.
2. Confirm `[package].version` in `Cargo.toml`.
3. Run `ship-release`.

`ship-release` verifies a clean git tree, pushes the branch and a `v<version>` tag, then commits a version bump with `[skip ci]`. A `v*` tag triggers `.github/workflows/ci.yml`, which runs tests, builds `--profile dist` binaries for Linux (`x86_64` and `arm64` inside `rust:1-bookworm` for glibc 2.36 compatibility, bundled with `assets/rustymd.png`) and macOS (`arm64` `RustyMD.app` via `packaging/macos/bundle.sh`, signed ad-hoc), and uploads the `.tar.gz` archives, `SHA256SUMS`, and `install.sh` to GitHub Releases. `clippy` runs in a separate job so new `stable` lints do not block releases.

## Install

Install from GitHub Releases:

```bash
curl -fsSL https://github.com/AnswerDotAI/rustymd/releases/latest/download/install.sh | sh
```

On Linux, `install.sh` installs `~/.local/bin/rustymd`, copies the icon into `~/.local/share/icons/rustymd.png`, and writes `~/.local/share/applications/rustymd.desktop`. On macOS, it installs `RustyMD.app` into `/Applications` (falling back to `~/Applications` if `/Applications` is not writable) and symlinks `~/.local/bin/rustymd` to `RustyMD.app/Contents/MacOS/rustymd`.

Build and install from a local checkout (uses `--profile release` by default; pass `RUSTYMD_PROFILE=dist` for the stripped LTO binary):

```bash
./install.sh --local
RUSTYMD_PROFILE=dist ./install.sh --local
```
