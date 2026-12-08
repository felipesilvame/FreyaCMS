#!/bin/sh
# Rebuild the test plugin. Needs `rustup target add wasm32-unknown-unknown`.
set -e
cd "$(dirname "$0")/probe"
cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/probe.wasm ../probe.wasm
