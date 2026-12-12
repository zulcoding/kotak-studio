# ADR-0001: Own studio, own declarative format, agent-first core

Date: 2026-12-12
Status: accepted (Rizky)

## Decision

- Build a Roblox-*like* world/minigame platform in Rust + GPUI, playable via
  web with low graphics, starting simple with one minigame.
- **Not** a Roblox Studio clone and `.rbxl` is **not** our native format.
  Our studio, layout, and runtime are our own.
- Native world format is declarative text `world.json`: diffable,
  reviewable, agent-editable; source of truth.
- Humans (GPUI studio) and AI agents (CLI now, MCP next) are equal clients
  of one deterministic Rust core; every edit goes through a core operation.
- Importing/adopting `.rbxl`/`.rbxlx` into our format is a later slice,
  with an explicit unsupported-items report; scripts are sidecarred, not
  executed; no round-trip parity promised.
- Scripting: declarative behaviors first (slice 1); Luau for imperative
  scripts in slice 2, runtime chosen by a Rustia vs mlua spike
  (WASM size, determinism, sandbox limits, hot reload). rquickjs (JS/TS)
  is the fallback; raw user WASM modules and embedded Python are avoided
  as primary UGC scripting.

## Consequences

- rbx-native / rbx-dom are prior art and possible importer references,
  not a fork base.
- The web player currently mirrors core logic in JS; compiling the core
  to WASM is the next slice so JS becomes rendering only.
