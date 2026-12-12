# ADR-0003: Slice 2a — WASM core, schema_version, generic CLI, deterministic contract

Date: 2026-12-13
Status: accepted (Rizky approved starting slice 2, WASM core first)

## Decision

1. **One simulation everywhere.** `kotak-core` compiles to
   `wasm32-unknown-unknown` for the web player; the JS mirror of the
   tick logic is deleted. `web/game.js` is rendering + input only and
   steps the WASM sim through a fixed-step accumulator.
2. **Raw WASM exports, no wasm-bindgen/wasm-pack.** The boundary is tiny
   (world JSON in, state JSON out, integer milli-unit input), so plain
   `extern "C"` exports (`crates/kotak-core/src/wasm.rs`) + a small JS
   loader keep the toolchain to plain cargo and the bundle small:
   178,044 bytes, 65,602 gzipped (release, opt-level s + LTO + strip).
   `scripts/build-wasm.sh` rebuilds `web/kotak_core.wasm` (committed so
   the static web player works without a Rust toolchain).
3. **`schema_version: 1`** in `world.json`, enforced in
   `World::from_json` with a clear error for unknown versions; legacy
   files without the field load as v1. See `docs/WORLD_SCHEMA_V1.md`.
4. **Generic agent CLI verbs**: `set-prop <path> <json-value>`,
   `add-entity <entity-json>`, `remove-entity <id>` — all through core
   operations, validated before writing. `set-target` stays as a legacy
   alias. This is the surface a later MCP server wraps 1:1.
5. **Deterministic contract**: fixed `dt_ms = 16`, explicit RNG seed
   (`simulate --seed`, xorshift32), `state_hash` (FNV-1a over quantized
   state) in every simulate report. CI builds the WASM core and asserts
   native and WASM produce the identical hash for seed 42.

## Out of scope (later slices)

Rustia vs mlua scripting spike, MCP server, second minigame,
`.rbxl` import/adopt. Slice order per Gemini review 2026-12-13.
