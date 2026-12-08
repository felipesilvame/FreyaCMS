#!/bin/sh
# Rebuild the plugins the test suite installs. Needs `rustup target add wasm32-unknown-unknown`.
#
# `probe` lives here and exists only for tests. `shop` and `demopay` are the real plugins from
# plugins-src/, copied here as modules so the suite runs without building them first.
set -e
here="$(cd "$(dirname "$0")" && pwd)"

(cd "$here/probe" && cargo build --release --target wasm32-unknown-unknown)
cp "$here/probe/target/wasm32-unknown-unknown/release/probe.wasm" "$here/probe.wasm"

for name in shop demopay; do
    (cd "$here/../../../plugins-src/$name" && cargo build --release --target wasm32-unknown-unknown)
    cp "$here/../../../plugins-src/$name/target/wasm32-unknown-unknown/release/$name.wasm" "$here/$name.wasm"
done
