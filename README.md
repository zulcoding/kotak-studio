# 🌱 Kotak Studio — MVP slice 1

An **agent-first** Roblox-*like* game studio: Rust + GPUI studio, playable
via web with low graphics, starting with ONE simple minigame
(**Collect Berry** in a tiny village, "Desa Hijau Mini").

> **Not a Roblox Studio clone, and `.rbxl` is not our format** (Rizky,
> 2026-12-12). Our studio layout, our world format and our runtime are our
> own. Importing/adopting `.rbxl`/`.rbxlx` into our format is a planned
> later slice (see below) — prior art only, e.g. rbx-native / rbx-dom.

## The agent-first idea

A human and an AI agent are **equal clients of the same core**:

```
            ┌──────────────────────────────┐
  human ───▶│  GPUI studio (kotak-studio)   │──┐
            └──────────────────────────────┘  │
  agent ───▶│  CLI `kotak` (JSON in/out)    │──┼─▶ kotak-core ─▶ world.json
  agent ───▶│  MCP server (next slice)     │──┘   (authoritative,  (source of
            └──────────────────────────────┘       deterministic)  truth, text)
  player ──▶  web player (web/) reads world.json, low-graphics boxes
```

- `world.json` is declarative text: diffable, reviewable, agent-editable.
  No binary place file as source of truth.
- Every edit goes through a core operation (e.g. `World::set_target`),
  never ad-hoc file poking from the GUI.
- The game tick is deterministic: same inputs + dt ⇒ same result, so an
  agent can playtest headlessly and trust the result.
- The web player exposes `window.__kotak` (state/world/teleport/reset) so a
  headless agent can verify gameplay without a human.

## Layout

| Path | What |
|---|---|
| `world.json` | The world: ground, houses/trees/bushes (coloured boxes), spawn, rabbit, berries, minigame config |
| `crates/kotak-core` | World types, validation, deterministic tick (move/AABB collide/collect/win/rabbit-follow), bot simulator, tests |
| `crates/kotak-cli` | `kotak` binary — agent CLI, JSON output |
| `crates/kotak-studio` | GPUI studio shell: Explorer, top-down map preview, Properties, berry-target +/−, Save |
| `web/` | Static web player (Canvas pseudo-3D boxes, flat colours, blob shadows, capped pixel ratio, touch joystick) |

## Run it

```sh
export PATH="$HOME/.cargo/bin:$PATH"

# 1) Web player (serve project root so web/ can fetch ../world.json)
python3 -m http.server 8123
# open http://127.0.0.1:8123/web/   — WASD/arrows or touch joystick

# 2) Agent CLI
cargo run -p kotak-cli -- validate world.json
cargo run -p kotak-cli -- list world.json
cargo run -p kotak-cli -- simulate world.json        # headless bot playtest
cargo run -p kotak-cli -- set-target world.json 15   # edit via core API

# 3) GPUI studio (native)
cargo run -p kotak-studio -- world.json

# Tests
cargo test            # core + CLI (studio excluded from default-members)
```

## Agent command API (the contract)

All commands print one JSON object; exit 0 = ok, 1 = problem.

| Command | Result |
|---|---|
| `kotak validate [world.json]` | `{ok, world, problems[]}` |
| `kotak list [world.json]` | entities, spawn, target, berry count |
| `kotak simulate [world.json] [--max-seconds N]` | bot playtest report: won, collected, seconds, rabbit_following |
| `kotak set-target [world.json] <n>` | edits minigame target through core, rewrites world.json |

### Planned MCP tools (next slice, not built yet)

`world_get`, `world_validate`, `entity_list`, `entity_add`, `entity_move`,
`entity_remove`, `minigame_set_target`, `playtest_simulate`,
`playtest_screenshot` (web player headless), `world_save`.
Each maps 1:1 to a core operation, same as CLI/GUI — no agent-only backdoor.

## Minigame: Collect Berry

Blocky avatar, WASD/arrows + touch joystick. Berries sit in bushes
(20 placed, target 15, respawn 8s so it's always finishable). HUD is a
small pill top-right that fades after 4s idle and reappears on collect
(Rizky's HUD rule). At target: win card + Berry Rabbit follows you.
Restart button resets.

## Planned: `.rbxl` / `.rbxlx` importer (later slice, design only)

Goal: **adopt** an existing Roblox place into *our* format — not run it
as-is, not become Roblox Studio.

```
place.rbxl ─▶ parse (prior art: rbx-dom / rbx-native's rbx_binary+rbx_dom,
              MIT) ─▶ map instances ─▶ world.json + import-report.json
```

- Parts/Models → our box entities (position, size, colour, collidable);
  SpawnLocation → spawn; simple GUI/HUD → noted, not converted.
- Scripts (Luau) → saved as sidecar text files + listed in the report;
  **not executed** in slice 1 of the importer. Behaviour is re-authored
  against our minigame API (agent can help translate intent, not code).
- Everything unsupported (meshes, terrain, unions, decals, services…)
  goes into `import-report.json` as an explicit list — never silently
  dropped, never faked.
- Result is a normal `world.json` the agent/human then edits like any
  other world. No round-trip back to `.rbxl` promised.

## Scripting decision log

- **Slice 1 (now): declarative only.** Minigame behaviour is data in
  `world.json` (`kind`, `target`, radii, speeds) interpreted by kotak-core.
  No VM, no user code — smallest thing that plays.
- **Slice 2 candidate: Luau.** Gemini research (2026-12-12, confidence
  8/10): declarative first + Luau imperative scripting next; fallback
  JS/TS via rquickjs; avoid raw user WASM modules and embedded Python as
  primary UGC scripting. Gemini suggested **mlua** (C Luau via bindings).
- **Rustia** (slowchop/rustia) is our leading candidate to spike against
  mlua: pure-Rust Luau interpreter, deterministic replay native + browser
  WASM, fuel/memory limits, hot reload with rollback, targets standalone
  Luau 0.709, no Roblox services, no static type check. Gemini did not
  evaluate Rustia, so the slice-2 spike must compare **Rustia vs mlua**
  on: WASM build size, determinism, sandbox limits (tick budget/memory
  caps), hot reload.
- Planned script API shape (host functions only, sandboxed):

  ```lua
  function on_start(world) end
  function on_tick(dt) end
  function on_collect(player, berry) world.add_score(player, 1) end
  ```

  Scripts call host functions; they never touch the DOM/file/network
  directly. Biggest unknown to prototype: sandboxed Luau inside our Rust
  sim + WASM web build with deterministic budgets.

## Intentionally out of scope (slice 1)

Multiplayer, accounts, avatar shop/economy, Luau scripting runtime,
`.rbxl` import (designed above), real 3D/wgpu renderer, WASM build of
kotak-core (web player currently mirrors core logic in JS — honest gap,
next slice compiles core to WASM so JS is rendering only).

## Task record

- 2026-12-12: MVP slice 1 built per Rizky's direction: simple first, one
  minigame, agent-first, own format/studio (not Roblox Studio/.rbxl).
  Verified: `cargo test` 7/7 core tests pass (incl. bot finishes the
  minigame); `kotak validate/simulate/set-target` JSON ok (bot: won,
  15/15, rabbit following); web player screenshotted desktop + mobile +
  win card (`screenshots/web-*.png`); GPUI studio compiled and
  screenshotted under Xvfb (`screenshots/studio-gpui.png`).
  Rustia spike: NOT done in slice 1 (documented above as slice-2 spike
  vs mlua) — declarative first, per decision log.
