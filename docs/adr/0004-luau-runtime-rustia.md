# ADR-0004: Luau scripting runtime = Rustia

Status: accepted (spike slice 2b, 2026-12-13; integration slice 2c)
Evidence: docs/spikes/slice2b-rustia-vs-mlua.md

## Decision
Use Rustia (pure-Rust Luau interpreter, deterministic builder,
default-features off) as the scripting runtime in kotak-core, native
and wasm32-unknown-unknown. Declarative world rules remain the primary
80% path; Luau is the imperative layer with per-tick fuel + memory caps.

## Why not mlua
mlua (C++ Luau) is ~15x faster native, but does not build for bare
wasm32-unknown-unknown without wasi-sdk/Emscripten (measured:
missing C/C++ sysroot headers). That breaks the single-toolchain,
no-JS-import web player from slice 2a. Rustia builds clean with plain
cargo, +441 KB gz, WASM tick p99 1.97 ms (target <4), deterministic
hash native == WASM, fuel/memory sandbox errors cleanly.

## Consequences
- Web bundle grows to ~573 KB gz when integrated.
- Fuel-first sandboxing: memory cap trips slowly (~1.1 s churn at
  8 MiB), so per-tick fuel is the primary guard.
- Young dependency (0.2.0): pin exact version, keep host API narrow,
  fallback is declarative + rquickjs or mlua native-only tooling.
