# Slice 2b spike: Rustia vs mlua

Reproduce (from repo root, cargo on PATH):

```sh
cd spikes/rustia-spike && cargo run --release
cargo build --release --target wasm32-unknown-unknown --lib
cd ../.. && node spikes/bench-wasm.mjs spikes/rustia-spike/target/wasm32-unknown-unknown/release/rustia_spike.wasm
cd spikes/mlua-spike && cargo run --release
cargo build --release --target wasm32-unknown-unknown --lib   # expected to fail without wasi-sdk/emscripten sysroot
```

Shared workload: `common.luau` (200 entities/tick, hash), `minigame.luau`.
Results + verdict: `docs/spikes/slice2b-rustia-vs-mlua.md`.
Spike crates are standalone workspaces, excluded from the root workspace/CI.
