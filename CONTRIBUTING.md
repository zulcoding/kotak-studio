# Workflow

Same workflow as Rizky's other Rust projects (ai-browser, Lekuvo, RetroAmp,
Standboard). Best practice first, keep it simple.

## Rules

1. **All work goes through a PR.** One task = one branch = one PR.
   Branch names: `feat/<slug>`, `fix/<slug>`, `docs/<slug>`, `chore/<slug>`.
2. **Lead review before push.** The task lead (GLM via Pi, or Gemini as
   fallback) reviews the diff once before the branch is pushed.
3. **CI must be green** (`.github/workflows/ci.yml`: core+CLI tests, agent
   CLI smoke validate/simulate, web syntax check). The GPUI studio crate is
   excluded from CI (desktop toolchain); build + screenshot it locally and
   say so in the PR.
4. **Dot review ≥ 90/100** on the PR, max 3 fix loops. Dot reviews in PR
   comments and never merges.
5. **Rizky approves the merge.** Merge commit only — no squash, no rebase.
6. **ADR + CHANGELOG in a separate `docs:` commit** when a change makes a
   design decision (see `docs/adr/`).
7. Never claim done from a sent instruction — verify tests, CI, and UI
   (screenshot) first, and report what was actually checked.

## Agent-first surface

Agents are equal clients of the core: edit `world.json` only through core
operations / the `kotak` CLI (JSON in/out), playtest headlessly with
`kotak simulate`, and use `window.__kotak` hooks in the web player.
MCP server wrapping the same commands is a planned slice.

## Local checks

```sh
cargo test                                   # core + CLI
cargo run -p kotak-cli -- validate world.json
cargo run -p kotak-cli -- simulate world.json
cargo run -p kotak-studio -- world.json       # GPUI studio (desktop)
python3 -m http.server 8123                  # web player at /web/
```
