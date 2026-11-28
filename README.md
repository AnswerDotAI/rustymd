# RustyMD

RustyMD is a read-only native Markdown viewer for macOS and Linux. It parses documents with [mdhtml](https://github.com/AnswerDotAI/mdhtml) and draws them with [mdhtml2gpui](https://github.com/AnswerDotAI/mdhtml2gpui) on [GPUI](https://www.gpui.rs/).

## Install

Install the latest release:

```sh
curl -fsSL https://github.com/AnswerDotAI/rustymd/releases/latest/download/install.sh | sh
```

Prebuilt releases target Linux (`x86_64` and `arm64`) and Apple silicon macOS (`arm64`, macOS 14 or newer). `install.sh` verifies the downloaded archive against `SHA256SUMS` before installing. If the repository is private, run `gh auth login` and fetch the installer through `gh`:

```sh
gh api repos/AnswerDotAI/rustymd/contents/install.sh -H 'Accept: application/vnd.github.raw' | sh
```

- **Linux:** installs `~/.local/bin/rustymd`, copies the icon to `~/.local/share/icons/rustymd.png`, and writes `~/.local/share/applications/rustymd.desktop` for `.md` and `.ipynb` files.
- **macOS:** installs `RustyMD.app` into `/Applications` (or `~/Applications` if `/Applications` is not writable) and symlinks `~/.local/bin/rustymd` to `RustyMD.app/Contents/MacOS/rustymd`. The bundle is ad-hoc signed. Installs run through `install.sh` open without a Gatekeeper prompt. If you download an archive in a browser, clear its quarantine flag with `xattr -dr com.apple.quarantine /Applications/RustyMD.app`.

Set `RUSTYMD_VERSION` (for example `v0.1.0`), `RUSTYMD_INSTALL_DIR` (defaults to `$XDG_BIN_HOME` or `~/.local/bin`), `RUSTYMD_APP_DIR` (macOS bundle directory), or `RUSTYMD_REPO` to override defaults.

To build and install from a local checkout:

```sh
./install.sh --local
```

This builds with `--profile release` and installs the binary with desktop integration. Set `RUSTYMD_PROFILE=dist` to build the stripped LTO binary.

## Usage

```sh
rustymd path/to/file.md
rustymd first.md second.md
rustymd --dark demo.md
rustymd
```

Passing one or more paths opens one window per file. Running `rustymd` with no arguments opens an empty window. Pass `--dark` or `--light` to override the system appearance.

- Press `Cmd+O` on macOS (`Ctrl+O` on Linux) to choose a Markdown or `.ipynb` notebook file.
- Open `.md`, `.markdown`, or `.ipynb` files from macOS Finder ("Open With...") or your Linux launcher. On macOS, clicking the Dock icon reopens a window when none are open.
- Light and dark themes follow the system appearance and update live when it changes.
- Fenced code blocks highlight with `lumis` (VS Code light and dark themes) across 17 languages (`rust`, `python`, `bash`, `javascript`, `typescript`, `tsx`, `json`, `toml`, `yaml`, `html`, `css`, `markdown`, `sql`, `c`, `go`, `diff`).
- Document rendering follows [mdhtml2gpui](https://github.com/AnswerDotAI/mdhtml2gpui): numbered headings, cross-references, tables, callouts, interactive collapsible `::: details` panels, footnotes, bibliographies, definition lists, figures, and relative local images. Run `rustymd demo.md` to preview all supported features. Math and raw format blocks currently show as muted monospace source.

## Development

See [DEV.md](DEV.md) for prerequisites, build and test commands, Cargo profiles, and releasing with `ship-release`.

## License

Apache-2.0.
