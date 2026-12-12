# ADR-0002: Rename to Kotak Studio

Date: 2026-12-13
Status: accepted (Rizky)

## Decision

- The own-version studio is named **Kotak Studio**; the game will be named
  **Kotak** (Rizky, 2026-12-13). This replaces the working name
  "Agent Blox Studio", which was too close to Roblox Studio and hard to
  search for.
- Crates renamed `blox-core|blox-cli|blox-studio` →
  `kotak-core|kotak-cli|kotak-studio`; CLI binary `blox` → `kotak`;
  web hooks `window.__blox` → `window.__kotak`.
- ADR-0001 stays as the historical record of the own-format/agent-first
  decision; only its product name is superseded by this ADR.
- This track (own studio, own `world.json` format) stays separate from
  the Roblox-like web-studio track (rustudio/.rbxl). No GPL code from
  that track enters this repo.
