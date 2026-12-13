---
title: Each tick sets activities, then places::assign, then needs/work; restore_mult from places feeds update_needs
tags: [sim, tick, places, needs]
---

# Tick order: places before needs

## Context
Changing the hourly `Sim::tick` in `crates/gm_sim/src/sim.rs` (`place_everyone` repeats the first half for a new game, without spending the hour), or adding something that scales what an activity restores.

## Rule
The hour runs in two passes: (1) every character's activity is set from the schedule; (2) `places::assign` gives everyone a `Doing` (spot, pose, company, `restore_mult`), *then* each character gets needs (`mood::update_needs` multiplies by `doing.restore_mult`), work (`work_hour` + `places::place_worker`), prayer, training and refresh.

## Why
Seating needs everyone's activity first (who is eating this hour, who sits with whom), and needs must see the result: eating while upset at the table (0.8x) or sleeping on the floor (0.6x rest) only work if `restore_mult` is set before `update_needs`.

## How to apply
Keep `assign` between the two passes. New "this hour restores less or more" effects go into `Doing.restore_mult` from `places.rs`, not into a new multiplier in `mood.rs`.
