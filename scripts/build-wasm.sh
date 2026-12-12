#!/bin/sh
# Build kotak-core to WASM for the web player (slice 2a, ADR-0003).
# Plain cargo + raw exports; no wasm-pack/wasm-bindgen needed.
set -eu
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."
rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
cargo build --locked --release -p kotak-core --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/kotak_core.wasm web/kotak_core.wasm
ls -l web/kotak_core.wasm
gzip -c web/kotak_core.wasm | wc -c | xargs echo "gzipped bytes:"
