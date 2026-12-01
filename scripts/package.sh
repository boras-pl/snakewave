#!/bin/sh
# Build and package the Snakewave release artifact.
#
# Usage:  scripts/package.sh [linux|windows]
#   linux     (default, host build)  — dist/snakewave-<version>-linux-<arch>.tar.gz
#   windows   (cross-compiled)       — dist/snakewave-<version>-windows-<arch>.zip
#
# Contents of the artifact (same for both):
#   - snakewave / snakewave.exe  (the release binary, top-level)
#   - README.md                  (at the repository root)
#   - LICENSE-MIT                (at the repository root — required)
#   - LICENSE-APACHE             (at the repository root — required)
#
# Reproducibility: the build uses --locked so it resolves exactly the
# versions recorded in Cargo.lock. The toolchain is pinned by
# rust-toolchain.toml.
#
# The windows target (x86_64-pc-windows-gnu) requires the rustup target
# (rustup target add x86_64-pc-windows-gnu) and a working "x86_64-w64-mingw32-gcc"
# cross-compiler on the host (wired up by .cargo/config.toml). It also
# requires "zip" on the host.
set -eu

root="$(pwd)"
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' crates/snakewave/Cargo.toml | head -1)"

kind="${1:-linux}"
case "$kind" in
    linux)
        triple=""
        binary="target/release/snakewave"
        os_name="linux"
        ext="tar.gz"
        ;;
    windows|win|windows-gnu)
        triple="x86_64-pc-windows-gnu"
        binary="target/${triple}/release/snakewave.exe"
        os_name="windows"
        ext="zip"
        ;;
    *)
        echo "!! unknown target '$kind' (use 'linux' or 'windows')" >&2
        exit 1
        ;;
esac

arch="$(uname -m)"
dist="dist"
tarball="${dist}/snakewave-${version}-${os_name}-${arch}.${ext}"
tarball_abs="$root/$tarball"

echo ">> Building Snakewave ${version} (${os_name}-${arch}, release profile, --locked)"
if [ -n "$triple" ]; then
    command -v zip >/dev/null || { echo "!! zip not found — install it to package the windows artifact" >&2; exit 1; }
    cargo build --release --locked --target "$triple" -p snakewave
else
    cargo build --release --locked -p snakewave
fi

if [ ! -f "$binary" ]; then
    echo "!! expected binary not found: $binary" >&2
    exit 1
fi

# License texts are mandatory — a packaged artifact without them would be
# undistributable. Fail loudly rather than ship an unlicensed artifact.
for f in LICENSE-MIT LICENSE-APACHE; do
    if [ ! -f "$f" ]; then
        echo "!! $f not found at repo root — refusing to package without license texts" >&2
        exit 1
    fi
done

mkdir -p "$dist"

# Assemble a temporary staging dir, then pack it — the binary is at the
# top level regardless of platform.
staging="$(mktemp -d)"
trap 'rm -rf "$staging"' EXIT

binary_name="$(basename "$binary")"
cp "$binary" "$staging/$binary_name"

files="$binary_name"
if [ -f README.md ]; then
    cp README.md "$staging/README.md"
    files="$files README.md"
else
    echo "!! README.md not found at repo root — packaging binary + licenses only" >&2
fi
cp LICENSE-MIT LICENSE-APACHE "$staging/"
files="$files LICENSE-MIT LICENSE-APACHE"

# Unquoted expansion is intentional: word-splits the file list.
# shellcheck disable=SC2086
if [ "$ext" = "zip" ]; then
    (cd "$staging" && zip -X "$tarball_abs" $files)
else
    tar -czf "$tarball_abs" -C "$staging" $files
fi

# verify the archive is readable
if [ "$ext" = "zip" ]; then
    unzip -t "$tarball_abs" >/dev/null
else
    tar -tzf "$tarball_abs" >/dev/null
fi

tarball_rel="$tarball"
echo ">> Packaged: $tarball_rel"
echo ">> Contents:"
if [ "$ext" = "zip" ]; then
    unzip -l "$tarball_abs"
else
    tar -tzf "$tarball_abs"
fi
