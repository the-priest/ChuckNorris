#!/bin/bash
# tools/mac/build.sh <arm64|x86_64> <folder>: Chuck.app for that kind of Mac, on either kind. After tools/mac/libs.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
arch="$1"; to="$2"; me="$(uname -m)"
t="${arch/arm64/aarch64}-apple-darwin"; p="$HOME/chuck-libs/$arch"; tools="$HOME/chuck-libs/$me"
rustup target add "$t" >/dev/null 2>&1 || true
export PKG_CONFIG="$tools/bin/pkg-config" PKG_CONFIG_LIBDIR="$p/lib/pkgconfig:$p/share/pkgconfig" PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR=/ MACOSX_DEPLOYMENT_TARGET=11.0
# (while it is only a program and no app yet, it finds them where they are)
export RUSTFLAGS="-C link-arg=-Wl,-rpath,$p/lib -C link-arg=-Wl,-headerpad_max_install_names"
cargo build ${PROFILE---release} --locked -p chuck --target "$t"
mkdir -p "$to"
CHUCK_LIBS="$p" CHUCK_TOOLS="$tools" tools/mac/app.sh "target/$t/release/chuck" "$to"
