# Changelog

## Unreleased

- MVP slice 1: agent-first studio skeleton — declarative `world.json`
  (own format, not `.rbxl`), deterministic Rust core, agent CLI
  (`validate|list|simulate|set-target`), GPUI studio shell, low-graphics
  web player, Collect Berry minigame (target 15, rabbit follows on win).
- Scripting decision: declarative behaviors first; Luau in slice 2 with a
  Rustia vs mlua spike (see README decision log).
- Repo workflow: PR + CI + Dot review ≥90 + merge commit only
  (see CONTRIBUTING.md).
