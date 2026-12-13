---
title: Run Godot headless with a perl alarm (macOS has no timeout), re-import after adding scripts, use main.gd test args for screenshots
tags: [godot, testing, screenshots, macos]
---

# Running Godot for checks

## Context
Running the Godot project (`godot/`, Godot 4.8 at `/opt/homebrew/bin/godot`, gdext built for `api-4-7` by `scripts/build-godot.sh`) from scripts or an agent shell.

## Rule
- Use `godot --headless ...`; plain `godot --version` can hang on the first macOS launch.
- Wrap runs with `perl -e 'alarm 120; exec @ARGV' godot ...` (no `timeout` on macOS; `scripts/smoke-godot.sh` does this).
- After adding a `.gd` file, run `godot --headless --path godot --import` once.
- Screenshots: `godot --path godot -- --screenshot PATH --frames N`, plus `--hours N`, `--speed 0-4` and `--cam X,Z,DIST` (with a space; `--cam=` isn't parsed).

## Why
These were each hit while checking scenes: hung runs, scripts missing their class until imported, and `--cam=...` silently ignored.

## How to apply
Check visual changes with a screenshot run, not by guessing. Test runs set `testing` in `main.gd`, which also stops `_autosave`; keep new test args inside that flag so they never overwrite the player's save.
