---
title: Placement and seating use the mix() hash, never world.rng, so adding presentation detail doesn't change game outcomes
tags: [sim, places, determinism, rng]
---

# Placement uses a hash, not the world RNG

## Context
Writing or changing anything in `crates/gm_sim/src/places.rs` (seats, beds, loose standing spots, leisure outdoors, seat order at meals) or other code that only decides *where* someone stands or which of several equal spots they get.

## Rule
Pick with `mix(id.to_u64(), world.tick)` (or a salt) and `frac(h, shift)`, not `world.rng`. `world.rng` is only for rolls that are game rules (combat, events, deaths, sneaking past enemies).

## Why
Every draw from `world.rng` shifts all later rolls. If where people stand used it, adding one more chair or spot would change who dies in next week's raid, and same-seed tests and balance runs would drift for cosmetic reasons.

## How to apply
New cosmetic choices: hash the character id with the tick and a constant salt (`id ^ 0x5EED`). If a choice later becomes a rule (it changes needs, thoughts or loot), decide on purpose whether it should move to `world.rng`, and expect seeded test results to change.
