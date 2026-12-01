#!/bin/sh
# Build and package the Snakewave release artifact.
#
# Usage:  scripts/package.sh
# Output: dist/snakewave-<version>-linux-<arch>.tar.gz
#
# Contents of the tarball:
#   - snakewave           (the release binary)
#   - README.md           (at the repository root)
#   - LICENSE-MIT         (at the repository root — required)
#   - LICENSE-APACHE      (at the repository root — required)
#
# Reproducibility: the build uses --locked so it resolves exactly the
# versions recorded in Cargo.lock. The toolchain is pinned by
# rust-toolchain.toml.
set -eu

root="$(pwd)"
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' crates/snakewave/Cargo.toml | head -1)"
arch="$(uname -m)"

binary="target/release/snakewave"
dist="dist"
tarball="${dist}/snakewave-${version}-linux-${arch}.tar.gz"

echo ">> Building Snakewave ${version} (linux-${arch}, release profile, --locked)"
cargo build --release --locked -p snakewave

if [ ! -f "$binary" ]; then
    echo "!! expected binary not found: $binary" >&2
    exit 1
fi

# License texts are mandatory — a packaged artifact without them would be
# undistributable. Fail loudly rather than ship an unlicensed tarball.
for f in LICENSE-MIT LICENSE-APACHE; do
    if [ ! -f "$f" ]; then
        echo "!! $f not found at repo root — refusing to package without license texts" >&2
        exit 1
    fi
done

mkdir -p "$dist"

repo_files="LICENSE-MIT LICENSE-APACHE"
if [ -f README.md ]; then
    repo_files="README.md $repo_files"
else
    echo "!! README.md not found at repo root — packaging binary + licenses only" >&2
fi

# Unquoted expansion is intentional: word-splits the file list.
# shellcheck disable=SC2086
tar -czf "$tarball" -C target/release snakewave -C "$root" $repo_files

# verify the tarball is readable
tar -tzf "$tarball" >/dev/null

echo ">> Packaged: $tarball"
echo ">> Contents:"
tar -tzf "$tarball"
