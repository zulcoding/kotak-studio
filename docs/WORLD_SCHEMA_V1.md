# world.json — schema_version 1

`world.json` is Kotak Studio's own declarative world format (not `.rbxl`).
It is the source of truth: human and agent edit it through core
operations / the `kotak` CLI, never ad-hoc.

## Versioning

- Top-level `"schema_version": 1` is required for new files.
- Files without the field (slice-1 legacy) load as version 1.
- Any other value is **rejected with a clear error**
  (`unsupported schema_version N (supported: 1)`) by
  `World::from_json`, so `kotak validate`, the studio and the web WASM
  core all refuse unknown formats instead of guessing.
- `"version": 1` (slice-1 field) is kept for compatibility; new code
  keys off `schema_version`.

## Shape

| Field | Type | Meaning |
|---|---|---|
| `name` | string | World display name |
| `schema_version` | int = 1 | Format version (above) |
| `ground` | `{size:[w,d], color}` | Ground plane, world units, centred at 0,0 |
| `spawn` | `[x,z]` | Player spawn |
| `rabbit` | `{name,pos,color}` | Companion NPC |
| `minigame` | `{kind,target,collect_radius,respawn_seconds,player_speed}` | Declarative minigame config; `kind` is `collect_berry` in v1 |
| `entities[]` | `{id,kind,name,pos:[x,z],size:[w,h,d],color,roof_color?,collidable}` | Box entities; `id` unique |
| `berries[]` | `[x,z][]` | Collectible positions |

Validation (`kotak validate`): target ≥ 1, berries present and finishable
(count ≥ target or respawn on), spawn/entities/berries inside ground,
unique entity ids, positive entity sizes.

## Deterministic contract (slice 2a)

- Fixed step: `FIXED_DT_MS = 16` ms. Every client (CLI `simulate`,
  GPUI studio, web WASM player) advances the sim in whole fixed steps;
  the web player uses an accumulator, never a variable frame dt.
- Explicit RNG seed: `kotak simulate --seed N` (default 1); xorshift32,
  integer-only, identical native and WASM.
- `state_hash`: FNV-1a over quantized state (positions/cooldowns to
  milli-units, collected, won, ticks, RNG state). Same world + seed +
  inputs ⇒ same hash on native and WASM; CI asserts hash parity between
  `kotak simulate --seed 42` and the WASM build under node.
