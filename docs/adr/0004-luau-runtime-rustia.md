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
cargo, +441–507 KB gz growth (7.7–8.7× current bundle; integrated
size unmeasured until slice 2c), WASM tick p99 1.97 ms (target <4),
determinism held across 30 repeated runs of the spike workload
(3 seeds × 5 native + 5 WASM, hash native == WASM per seed — scoped
claim, not a general guarantee), fuel/memory sandbox errors cleanly.

## Consequences
- Web bundle grows from 66,050 B gz to an estimated 507–573 KB gz
  when integrated (exact size measured in slice 2c).
- Fuel-first sandboxing demonstrated: memory cap alone trips slowly
  (~1.0–1.1 s churn at 8 MiB), but at fuel=50k/tick (tick200 fits
  25k) all tested allocation bombs stop in ≤6.4 ms. Slice 2c starts
  at 50k fuel/tick and re-runs bomb tests native+WASM in-core;
  untested bomb shapes remain an open risk until then.
- Young dependency (0.2.0): pin exact version, keep host API narrow,
  fallback is declarative + rquickjs or mlua native-only tooling.
