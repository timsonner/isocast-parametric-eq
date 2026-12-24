#!/bin/sh
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
target="${CARGO_TARGET_DIR:-${TMPDIR:-/tmp}/isocast-parametric-eq}"
cd "$here"
CARGO_TARGET_DIR="$target" cargo build --release --target wasm32-wasip2
cp "$target/wasm32-wasip2/release/parametric_eq.wasm" "$here/parametric_eq.wasm"
echo "built $here/parametric_eq.wasm ($(wc -c <"$here/parametric_eq.wasm" | tr -d ' ') bytes)"
