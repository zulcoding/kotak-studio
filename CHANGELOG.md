# Changelog

## Unreleased

- Dot fix round (PR #3, 87/100 → re-review): fuel-first sandbox
  demonstrated (fuel=50k stops all tested allocation bombs ≤6.4 ms;
  tick200 fits 25k fuel, slice 2c starts at 50k not 200k), determinism
  repeated 3 seeds × 5 native + 5 WASM runs identical per seed (claim
  scoped to spike workload), spike deps exact-pinned with committed
  lockfiles, bundle-growth math corrected (+441–507 KB gz, 7.7–8.7×).

- Slice 2b spike: Rustia vs mlua Luau runtime measured (wasm32 build,
  size, tick p50/p99 native+WASM, determinism, sandbox fuel/memory,
  minigame script). Verdict: adopt Rustia (ADR-0004); mlua C++ needs
  wasi-sdk/Emscripten for bare WASM. Report:
  docs/spikes/slice2b-rustia-vs-mlua.md, code in spikes/ (excluded
  from workspace/CI). No game/web behavior change.

- Dot review fix round (PR #2, 84/100 → re-review): CLI/core reject
  non-finite / out-of-f32-range numeric edits before mutating (they
  serialized as JSON `null` and bricked the world file), `validate()`
  flags non-finite floats, CLI save round-trip guard, regression test;
  CI now parity-tests the committed `web/kotak_core.wasm` before
  rebuilding it, so a stale shipped module fails CI.
- Slice 2a: kotak-core to WASM for the web player (JS sim mirror
  deleted; raw exports, 65,602 B gzipped), `schema_version: 1` enforced,
  generic CLI `set-prop|add-entity|remove-entity` (`set-target` legacy),
  deterministic contract fixed dt_ms=16 + `--seed` + `state_hash` with
  native/WASM hash parity in CI. See ADR-0003 + docs/WORLD_SCHEMA_V1.md.

- Renamed to **Kotak Studio** (game: **Kotak**), replacing the working
  name "Agent Blox Studio" (Rizky, 2026-12-13; see
  docs/adr/0002-rename-kotak-studio.md). Crates `kotak-core|kotak-cli|
  kotak-studio`, CLI binary `kotak`, web hooks `window.__kotak`.
- MVP slice 1: agent-first studio skeleton — declarative `world.json`
  (own format, not `.rbxl`), deterministic Rust core, agent CLI
  (`validate|list|simulate|set-target`), GPUI studio shell, low-graphics
  web player, Collect Berry minigame (target 15, rabbit follows on win).
- Scripting decision: declarative behaviors first; Luau in slice 2 with a
  Rustia vs mlua spike (see README decision log).
- Repo workflow: PR + CI + Dot review ≥90 + merge commit only
  (see CONTRIBUTING.md).
