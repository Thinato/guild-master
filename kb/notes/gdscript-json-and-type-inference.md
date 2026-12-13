---
title: GDScript pitfalls - JSON ids come back as floats, := can't infer from a Dictionary, Dictionary-or-null returns infer as null
tags: [godot, gdscript, bridge, json]
---

# GDScript pitfalls

## Context
Writing GDScript in `godot/scripts/` that reads snapshots (JSON from `gm_godot`) or sends commands back.

## Rule
- Snapshot numbers are floats in GDScript: wrap ids in `int(...)` before putting them in a command.
- `var x := dict["k"] * 2` doesn't compile (can't infer); write `var x: float = dict["k"] * 2`.
- A function that returns a Dictionary or `null` gets inferred as returning null; return `{}` and test `is_empty()`.

## Why
Commands are parsed by serde in Rust: `3.0` where a `u64` id is expected fails, and the command does nothing. The other two are GDScript typing errors that show up only when the script loads.

## How to apply
Look at these first when a command from the UI "does nothing" or a script fails to parse. The headless smoke test (`scripts/smoke-godot.sh`) catches parse errors.
