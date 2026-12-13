# Slice 2b spike: Rustia vs mlua (Luau runtime)

Date: 2026-12-13. Machine: Muse VM (1.5 shared CPU — absolute times are
pessimistic; ratios and pass/fail vs targets are the signal).
Versions: rustia =0.2.0 (default-features off, deterministic builder),
mlua =0.12.3 (features luau+vendored, Luau 748 C++) — exact pins in
spike Cargo.toml files, spike Cargo.lock files committed.
Workload: `spikes/common.luau` — 200 entities moved/hashed per tick,
host evals `return tick()` each tick (includes chunk compile overhead in
both; integration should cache the function). 1,000 ticks.
Reproduce: `spikes/README.md`.

## Measurements (real runs, this machine)

| Check | Rustia 0.2.0 | mlua 0.12.3 (Luau C++) |
|---|---|---|
| Native tick200 p50 / p99 | 0.72 ms / 0.99–1.66 ms | 0.050 ms / 0.080 ms |
| wasm32-unknown-unknown build | **Clean**, plain cargo, no JS imports (default-features off) | **Fails**: needs clang++ + C/C++ sysroot; with clang++ 23 present: `fatal error: 'string.h' file not found` / `'climits' file not found` — requires wasi-sdk or Emscripten toolchain |
| WASM size (spike lib, opt s+LTO+strip) | 1,487,160 B, **507,219 B gz** | n/a (no build) |
| Gzip size vs current kotak_core.wasm (66,050 B gz) | spike standalone 507,219 B gz = **7.7×** current bundle. Integrated size is unmeasured until slice 2c: between 507,219 B gz (spike alone, shared std counted once) and 573,269 B gz (naive additive upper bound 507,219+66,050), i.e. growth **+441,169 to +507,219 B (+668% to +768%)** | unknown |
| WASM tick200 p50 / p99 (node) | 1.20 ms / 1.97 ms | n/a |
| Determinism 1,000 ticks | hash `2489145640` native **== WASM** | hash `2489145640` native (same as Rustia — script is integer math); WASM unmeasured |
| Infinite loop sandbox | fuel 200k → error in **3.6 ms** (`instruction fuel exhausted`, source span shown; pcall cannot catch fuel per docs) | interrupt budget 200k callbacks → error in **3.0 ms** (Luau has no instruction hooks in mlua; `set_interrupt` is the mechanism) |
| Allocation bomb, 8 MiB cap | clean `not enough memory` error, host alive, but **1,089 ms** to trip | clean `memory error`, host alive, **34 ms** to trip |
| LLM-style minigame script | `score=15/15 time_left=46 won=true` (typed annotations, `+=`, string.format, ipairs) | identical output |
| Runtime error quality | `cannot access y: the indexed value is nil` + span + original message | `attempt to index nil with 'y'` + traceback |
| Syntax error quality | parse error + span + help hint | parse error, no span graphic |

Targets (Gemini): native p99 <2 ms ✓ both; WASM p99 <4 ms ✓ Rustia
(1.97 ms), mlua unmeasurable without extra toolchain.

## Dot fix round evidence (PR #3, 87/100 → re-review)

### P2-01 fuel-first sandbox (demonstrated)
Earlier slow memory trip (~1,089 ms; rerun 996 ms) used fuel=50M, i.e.
memory cap alone. With planned per-tick fuel + 8 MiB cap, all bombs
error cleanly via fuel, host alive (native, this VM):

| Bomb | fuel=200k | fuel=50k |
|---|---|---|
| table-bomb (table+string.rep churn) | 18.9 ms | **4.6 ms** |
| string-churn (quadratic concat) | 103.9 ms | **6.4 ms** |
| single huge string.rep 64 MiB | 0.08 ms | **0.05 ms** |

Fuel sizing: one tick200 fails at fuel=10k, fits at 25k. So slice 2c
starts at fuel=50k/tick (≈2× tick200 headroom), not 200k — 200k still
permits a ~104 ms string-churn hitch. Residual open risk: bomb shapes
not tested here (e.g. metatable/coroutine abuse) and WASM-side timing
of the same bombs; slice 2c must re-run these in the integrated core,
native + WASM, before scripts ship to players.

### P2-02 determinism repeated (this workload only)
3 seeds × 5 runs × 1,000 ticks, native and WASM/node — every run
identical per seed, native == WASM per seed:

| Seed | Native hash (5/5) | WASM hash (5/5) |
|---|---|---|
| 42 | 2489145640 | 2489145640 |
| 7 | 2944003664 | 2944003664 |
| 123456 | 3730173976 | 3730173976 |

Claim scope: determinism held for this integer-math workload across
30 runs. It is not proof for float-heavy scripts, stdlib surface not
exercised, or future Rustia versions; slice 2c CI parity must use a
scripted world and multiple seeds.

## Kill criteria check (Rustia)

- Clean wasm32: **pass** (plain cargo, no wasi-sdk/emscripten, no JS imports).
- Gzip delta >1.5 MB: **pass** (+441–507 KB growth, see size row).
- WASM p99 >5 ms simple loop: **pass** (1.97 ms).
- Fuel/memory bypass or host panic: **pass with caveat** — both limits
  error cleanly and the host survives; memory-cap alone trips slow
  (~1.0–1.1 s), but fuel-first at 50k stops all tested bombs ≤6.4 ms
  (P2-01 evidence above). Fuel is the primary guard. Also note: a first bomb variant
  (`string.rep('x',1024)` identical strings, interned) hit the fuel limit
  instead of memory — accounted memory ≠ process memory.
- Core Luau stdlib/semantics missing: **pass** for tested surface
  (tables, math, string.format/rep, ipairs, typed annotations ignored,
  compound assign). Not tested: coroutines, buffer/vector libs, metatables
  depth, `require` modules.

## Verdict

**Adopt Rustia as the Luau runtime for Kotak Studio (slice 2c integration).**

Why: it is the only candidate that builds for our exact web target
(wasm32-unknown-unknown, raw exports, no JS glue) with plain cargo —
same toolchain as slice 2a. Determinism native==WASM held on every repeated run of
this workload (table below; not a general guarantee), sandbox fuel/memory work, error messages are better for
agent/LLM authors, and size cost (+441–507 KB gz growth, 7.7–8.7×
current bundle) is acceptable for a
low-graphics web player. mlua is ~15× faster native and trips memory
caps faster, but its C++ Luau needs wasi-sdk/Emscripten for bare WASM
(upstream docs confirm: Emscripten CI, bare Wasm needs WASI imports +
Wasm exceptions) — that breaks our single-toolchain, no-JS-import web
story and adds a second runtime to keep deterministic.

Risks: Rustia is young (0.2.0, single small team); interpreter speed
headroom is ~2× under target on a slow VM, so heavy scripts need fuel
budgets and the declarative layer stays the 80% path; memory accounting
is slow to trip on its own (~1.0–1.1 s), but fuel-first budgets are now
demonstrated (below): at fuel=50k all tested bombs stop in ≤6.4 ms; compile-per-eval
overhead in this spike means real integration must cache installed
functions (Chunk::install/Exports) and re-benchmark.

Fallback if Rustia stalls: declarative rules + rquickjs (JS) was not
spiked — only needed if Rustia fails in integration; mlua native-only
remains an option for studio/CLI tooling, not the web player.

## Slice 2c integration steps

1. Add `rustia` (default-features off) to kotak-core behind the existing
   raw-export WASM boundary; script state lives in core, JS unchanged.
2. `world.json` gains optional `script` (Luau source name/inline) +
   declarative rules remain; schema_version stays 1 (additive).
3. Per-tick fuel budget (start **50k** — tick200 fits in 25k, bombs
   stop ≤6.4 ms; 200k allows a 104 ms string-churn hitch) + memory
   cap (8 MiB); budget
   exhaustion = script disabled + Output error, game continues.
4. Cache installed tick function; benchmark again native/WASM + hash
   parity in CI (extend slice 2a parity step with a scripted world).
5. Host API v1: read entities, queue moves/collects (deterministic
   apply-after-success), score/timer — no I/O, no clock, seeded RNG only.
