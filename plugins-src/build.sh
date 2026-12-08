#!/bin/sh
# Build a plugin from plugins-src/ and package it for FreyaCMS.
#
#   plugins-src/build.sh callout            writes plugins-src/callout/dist/callout-<version>.zip
#   plugins-src/build.sh callout --install  also copies it into plugins/, where the admin finds it
#
# Needs the WebAssembly target once: rustup target add wasm32-unknown-unknown
set -e

name="${1:?usage: plugins-src/build.sh <plugin> [--install]}"
root="$(cd "$(dirname "$0")/.." && pwd)"
source="$root/plugins-src/$name"

cd "$source"
cargo build --release --target wasm32-unknown-unknown

version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' plugin.toml | head -n 1)"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

cp plugin.toml "$stage/"
cp "target/wasm32-unknown-unknown/release/$name.wasm" "$stage/plugin.wasm"
for extra in icon.svg style.css script.js README.md LICENSE; do
    [ -f "$extra" ] && cp "$extra" "$stage/"
done

mkdir -p dist
rm -f "dist/$name-$version.zip"
(cd "$stage" && zip -q -X "$source/dist/$name-$version.zip" ./*)
echo "Packaged plugins-src/$name/dist/$name-$version.zip"

if [ "$2" = "--install" ]; then
    mkdir -p "$root/plugins/$name"
    cp "$stage"/* "$root/plugins/$name/"
    echo "Copied to plugins/$name. Open Plugins in the admin to turn it on."
fi
