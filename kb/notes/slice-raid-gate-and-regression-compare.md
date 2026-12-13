---
title: The gm_cli slice raids at avg level 20; compare balance changes against the old commit in a git worktree
tags: [balance, gm_cli, slice, testing]
---

# Slice raid gate and comparing balance

## Context
Changing dungeons, XP, gear or enemies, then running the `slice` demo or the `crates/gm_sim/tests/slice.rs` test, which plays the guild from Ember Mines to the Ashmaw raid.

## Rule
`crates/gm_cli/src/slice.rs` raids only when the average level is at least 20 (`raid_ready = avg >= 20`). To see whether a change made things better or worse, build the previous commit in a `git worktree` and run the same seeds on both.

## Why
Explorable dungeons added side fights, so parties reached the old gate (level 19) earlier but with less gear: 4 mine wipes and raid wipes collapsed the guild. At 20: 33 mine wins, 6 raid wins, 1 raid wipe. The worktree comparison is what showed it was the gate, not the new rooms.

## How to apply
If the slice gets worse after a content change, compare first, then check the level/gear timing before touching enemy stats. `cargo run --release -p gm_cli -- balance` gives boss win rates.
