# Design and technical decisions

Choices the design doc leaves open, defaulted so work can continue. Revisit any of them freely.

## Tech
- **Versions (checked 2026-12-12):** Rust 1.96 (edition 2024), gdext `godot` 0.5.6 with
  `api-4-7` (newest API level it ships), Godot 4.8 stable installed via Homebrew. GDExtension
  is forward-compatible, so 4.7 bindings run on 4.8. serde 1.0.230, ron 0.12.3,
  slotmap 1.1.1, rand 0.10.5, rand_chacha 0.10.0.
- **Bridge protocol is JSON strings** (`serde_json` in `gm_godot` only): Godot calls
  `send_command(json)` and `snapshot_json()` once per frame. Cheap enough at this scale,
  trivially testable headless, and keeps every Godot type out of `gm_sim`.
- **Content is embedded** into `gm_sim` with `include_str!` from `data/*.ron` as the default
  content set, and can also be loaded from a folder (mods later). The numbers still live
  only in the data files.
