#!/bin/sh
set -eu

REPO="${RUSTYMD_REPO:-AnswerDotAI/rustymd}"
VERSION="${RUSTYMD_VERSION:-}"
BASE_URL="${RUSTYMD_BASE_URL:-}"
BIN_DIR="${RUSTYMD_INSTALL_DIR:-${XDG_BIN_HOME:-$HOME/.local/bin}}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="${RUSTYMD_APP_DIR:-}"
PROFILE="${RUSTYMD_PROFILE:-release}"
tmp=""
staged=""
staged_app=""

cleanup() {
    if [ -n "$tmp" ]; then rm -rf "$tmp"; fi
    if [ -n "$staged" ]; then rm -f "$staged"; fi
    if [ -n "$staged_app" ]; then rm -rf "$staged_app"; fi
}
trap cleanup EXIT

usage() {
    cat <<EOF
Usage:
  curl -fsSL https://github.com/$REPO/releases/latest/download/install.sh | sh
  ./install.sh [--local]

Env: RUSTYMD_INSTALL_DIR (default: \$XDG_BIN_HOME or ~/.local/bin),
     RUSTYMD_APP_DIR (macOS bundle dir; default: /Applications or ~/Applications),
     RUSTYMD_PROFILE (for --local, default: release; use dist for stripped LTO),
     RUSTYMD_VERSION (e.g. v0.1.0), RUSTYMD_REPO, RUSTYMD_BASE_URL.
EOF
}

detect_target() {
    if [ -n "${RUSTYMD_TARGET:-}" ]; then echo "$RUSTYMD_TARGET"; return; fi
    os=$(uname -s)
    arch=$(uname -m)
    case "$os/$arch" in
        Linux/x86_64)              echo "linux-x86_64" ;;
        Linux/aarch64|Linux/arm64) echo "linux-arm64" ;;
        Darwin/arm64)              echo "macos-arm64" ;;
        *) echo "Unsupported platform: $os $arch (supported: linux-x86_64, linux-arm64, macos-arm64)." >&2; exit 1 ;;
    esac
}

verify_checksum() {
    archive="$1"; sums="$2"; asset="$3"
    expected=$(awk -v f="$asset" '$2 == f || $2 == "*" f { print $1; exit }' "$sums")
    [ -n "$expected" ] || { echo "Checksum entry for $asset not found in SHA256SUMS." >&2; exit 1; }
    if command -v sha256sum >/dev/null 2>&1; then
        actual=$(sha256sum "$archive" | awk '{ print $1 }')
    elif command -v shasum >/dev/null 2>&1; then
        actual=$(shasum -a 256 "$archive" | awk '{ print $1 }')
    else
        echo "Need sha256sum or shasum to verify download checksums." >&2; exit 1
    fi
    [ "$actual" = "$expected" ] || { echo "Checksum mismatch for $asset (expected $expected, got $actual)." >&2; exit 1; }
}

download_release() {
    asset="$1"; dest="$2"; tag=""
    if [ -n "$BASE_URL" ]; then
        base="${BASE_URL%/}"
        curl -fsSL -o "$dest/$asset" "$base/$asset"
        curl -fsSL -o "$dest/SHA256SUMS" "$base/SHA256SUMS"
        return
    fi
    if [ -n "$VERSION" ]; then
        case "$VERSION" in v*) tag="$VERSION" ;; *) tag="v$VERSION" ;; esac
        base="https://github.com/$REPO/releases/download/$tag"
    else
        base="https://github.com/$REPO/releases/latest/download"
    fi
    if command -v curl >/dev/null 2>&1 \
        && curl -fsSL -o "$dest/$asset" "$base/$asset" \
        && curl -fsSL -o "$dest/SHA256SUMS" "$base/SHA256SUMS"; then
        return
    fi
    if command -v gh >/dev/null 2>&1; then
        gh release download ${tag:+"$tag"} --repo "$REPO" -p "$asset" -p SHA256SUMS -D "$dest" --clobber
        return
    fi
    echo "Could not download $asset from $REPO. If $REPO is private, install gh and run 'gh auth login'." >&2
    exit 1
}

warn_path() {
    case ":${PATH:-}:" in
        *":$BIN_DIR:"*) ;;
        *) echo "Add $BIN_DIR to your PATH to run 'rustymd' from a terminal." ;;
    esac
}

install_linux() {
    bin_src="$1"; icon_src="$2"
    icon_dir="$DATA_DIR/icons"
    desktop_dir="$DATA_DIR/applications"
    mkdir -p "$BIN_DIR" "$icon_dir" "$desktop_dir"

    # Stage beside target so mv replaces a running binary atomically without ETXTBSY.
    staged="$BIN_DIR/.rustymd.tmp.$$"
    cp "$bin_src" "$staged"
    chmod 755 "$staged"
    mv -f "$staged" "$BIN_DIR/rustymd"
    staged=""

    icon_value="rustymd"
    if [ -n "$icon_src" ] && [ -f "$icon_src" ]; then
        cp "$icon_src" "$icon_dir/rustymd.png"
        icon_value="$icon_dir/rustymd.png"
    fi

    cat > "$desktop_dir/rustymd.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=RustyMD
Comment=Fast native Markdown and Jupyter notebook viewer
Exec=$BIN_DIR/rustymd %f
Icon=$icon_value
Terminal=false
Categories=Utility;TextTools;
MimeType=text/markdown;text/x-markdown;application/x-ipynb+json;
StartupWMClass=rustymd
EOF

    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$desktop_dir" >/dev/null 2>&1 || true
    fi

    if command -v ldd >/dev/null 2>&1; then
        missing=$(ldd "$BIN_DIR/rustymd" 2>/dev/null | grep 'not found' || true)
        if [ -n "$missing" ]; then
            echo "Warning: missing shared libraries required by rustymd:" >&2
            echo "$missing" >&2
        fi
    fi

    warn_path
    echo "Installed rustymd to $BIN_DIR/rustymd"
}

find_app_pids() {
    app_bin="$1"; bin_link="$2"
    ps -eo pid=,comm= 2>/dev/null | awk -v a="$app_bin" -v b="$bin_link" '
        {
            pid = $1
            sub(/^[[:space:]]*[0-9]+[[:space:]]+/, "")
            if ($0 == a || $0 == b) print pid
        }
    ' || true
}

stop_macos_app() {
    app_bin="$1/Contents/MacOS/rustymd"; bin_link="$2"
    pids=$(find_app_pids "$app_bin" "$bin_link")
    [ -n "$pids" ] || return 0

    # shellcheck disable=SC2086
    kill $pids 2>/dev/null || true
    i=0
    while [ "$i" -lt 20 ] && [ -n "$(find_app_pids "$app_bin" "$bin_link")" ]; do
        sleep 0.1
        i=$((i + 1))
    done

    pids=$(find_app_pids "$app_bin" "$bin_link")
    if [ -n "$pids" ]; then
        # shellcheck disable=SC2086
        kill -9 $pids 2>/dev/null || true
    fi
    echo "Stopped running RustyMD for upgrade."
}

install_macos_app() {
    app_src="$1"
    if [ -n "$APP_DIR" ]; then
        app_dir="$APP_DIR"
    elif [ -d /Applications ] && [ -w /Applications ]; then
        app_dir="/Applications"
    else
        app_dir="$HOME/Applications"
    fi
    mkdir -p "$app_dir" "$BIN_DIR"

    dest="$app_dir/RustyMD.app"
    new_app="$app_dir/.RustyMD.app.new.$$"
    old_app="$app_dir/.RustyMD.app.old.$$"
    staged_app="$new_app"
    cp -R "$app_src" "$new_app"

    stop_macos_app "$dest" "$BIN_DIR/rustymd"

    # Move existing bundle out first so mv never nests RustyMD.app inside RustyMD.app.
    if [ -e "$dest" ]; then mv "$dest" "$old_app"; fi
    if mv "$new_app" "$dest"; then
        staged_app=""
        rm -rf "$old_app"
    else
        if [ -e "$old_app" ] && [ ! -e "$dest" ]; then mv "$old_app" "$dest" || true; fi
        exit 1
    fi

    staged="$BIN_DIR/.rustymd.tmp.$$"
    ln -s "$dest/Contents/MacOS/rustymd" "$staged"
    mv -f "$staged" "$BIN_DIR/rustymd"
    staged=""

    lsregister="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
    if [ -x "$lsregister" ]; then
        "$lsregister" -f "$dest" >/dev/null 2>&1 || true
    fi

    warn_path
    echo "Installed RustyMD.app to $dest and linked $BIN_DIR/rustymd"
}

main() {
    local_mode=0
    while [ "$#" -gt 0 ]; do
        case "$1" in
            --local) local_mode=1 ;;
            -h|--help) usage; exit 0 ;;
            *) echo "Unknown option: $1" >&2; usage >&2; exit 1 ;;
        esac
        shift
    done

    if [ "$local_mode" -eq 1 ]; then
        [ -f "Cargo.toml" ] || { echo "Run --local from the rustymd checkout root (Cargo.toml not found)." >&2; exit 1; }
        cargo build --profile "$PROFILE"
        case "$PROFILE" in dev) profile_dir=debug ;; *) profile_dir="$PROFILE" ;; esac
        bin="target/$profile_dir/rustymd"
        if [ "$(uname -s)" = "Darwin" ]; then
            tmp=$(mktemp -d)
            ./packaging/macos/bundle.sh "$bin" "$tmp/RustyMD.app"
            install_macos_app "$tmp/RustyMD.app"
        else
            install_linux "$bin" "assets/rustymd.png"
        fi
        return
    fi

    target=$(detect_target)
    asset="rustymd-$target.tar.gz"
    tmp=$(mktemp -d)
    download_release "$asset" "$tmp"
    verify_checksum "$tmp/$asset" "$tmp/SHA256SUMS" "$asset"
    tar -xzf "$tmp/$asset" -C "$tmp"
    case "$target" in
        macos-*)
            [ -d "$tmp/RustyMD.app" ] || { echo "Archive $asset did not contain RustyMD.app." >&2; exit 1; }
            install_macos_app "$tmp/RustyMD.app"
            ;;
        *)
            [ -f "$tmp/rustymd" ] || { echo "Archive $asset did not contain a rustymd binary." >&2; exit 1; }
            install_linux "$tmp/rustymd" "$tmp/rustymd.png"
            ;;
    esac
}

main "$@"
