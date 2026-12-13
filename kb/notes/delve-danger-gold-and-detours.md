---
title: Leaders skip side rooms only if some fights are costly; danger_gold 150 and the ghoul warren exist so detours actually get skipped
tags: [expedition, dungeon, balance, leader]
---

# Dungeon detours need a real cost

## Context
Tuning `delve` in `data/balance.ron`, editing dungeon maps in `data/dungeons.ron`, or changing `expedition.rs` (`weigh_detour`, `mock_fight`, temperaments).

## Rule
A side branch is taken when its loot (average cache gold + nodes someone can gather) beats its harm. Harm comes from `mock_fight` on a cloned world: health lost + 0.5 per member downed + 3 if the party loses, ±30% noise, × `danger_gold` (150). Greedy (LootHungry) loot ×3, Cautious harm ×2.5, Reckless takes any fight.

## Why
Trash fights were so easy that harm was close to 0 and every detour was taken, so leaders never looked like they were making choices. Raising `danger_gold` from 60 to 150 and adding a costly, low-loot room (Ember Mines' `ghoul_warren`, 5 enemies) and an empty one (`caved_tunnel`) made skips happen.

## How to apply
After changing enemies, party power or these numbers, check that `greedy_leaders_search_more_than_cautious_ones` still passes and that a run still logs "nothing worth the detour". Every dungeon should have at least one branch that isn't worth it for a steady leader.
