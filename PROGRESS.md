# Progress

## Current milestone
M6 — Professions (next)

## Done
- M0: Cargo workspace (`gm_sim`, `gm_cli`, `gm_godot`), CI (fmt, clippy -D warnings, tests,
  engine-free check), CLAUDE.md, DECISIONS.md. Godot 4.8 installed (`/opt/homebrew/bin/godot`).

- M1: content DB from RON (`data/`, embedded + load_dir + validate), seeded ChaCha RNG,
  calendar (1 tick = 1 hour, 21-day seasons), stat modifier system (`stats.rs`), characters
  with traits/needs/thoughts/mood/effects, levels + level-gap XP table, specs with
  preferences (forced spec -> thought + Half-hearted effect, respec gold cost).
  Demo: `cargo run -p gm_cli -- mood`.

- M2: relationship graph (`relations.rs`: directed opinion, hidden chemistry, kin kinds,
  friend/rival thresholds with hysteresis, daily drift, party cohesion + party thoughts),
  social hour (`social.rs`: chats, arguments, mockery, duels), life cycle (`life.rs`:
  romance, births with trait/class/god inheritance, coming of age, old age/illness deaths,
  grief by tie, funerals soften grief, applicants incl. siblings of members).
  Demo: `cargo run --release -p gm_cli -- soak`. Test: `tests/soak.rs` (3 seeds x 10 years).

- M3: `data/gods.ron` (6 gods: deeds, blessings, wrath, tide boon/bane), `faith.rs`: favor +
  deeds (pray, duel, funeral, children, kin feud, hoard gold, forgotten dead), daily blessing /
  wrath / crisis -> conversion, zealot faith friction + same-faith chat bonus, Divine Tides
  chosen by worship (hungry vs complacent gods, repeat damping), omens as patch notes N days
  ahead, tide modifiers applied in `World::stat`. Demo: `gm_cli faith`.

- M4: `abilities.ron` (per class/spec, unlock levels, majors), gambits per spec in
  `classes.ron`, `enemies.ron` (Forgemaster Ulgrin dungeon boss, Ashmaw raid boss with cleave,
  pools, raid-wide, interruptible cast, summons, enrage), `dungeons.ron`, `injuries.ron`.
  `combat.rs`: steppable `Battle` (dt 0.25s, self-contained, serializable for the bridge),
  threat/taunts, movement, mistakes = base + traits + mood + snowball - cohesion, chemistry
  (friends cover, disliked get blamed, rage-quits), cowards flee, hothead early pulls, tank-
  healer duo synergy, vendetta damage, Plan (interrupter, cooldown timing), Orders (focus,
  pull back, cooldowns). `resolve`: XP, deeds, blame/cover thoughts, death rolls (wipe worse),
  Morrow's Reprieve cheats death, injuries, bonds, vengeance/avenged. `injury.rs`: healing,
  scars, laid-up -> Recovering. Duels injure. Demo: `gm_cli combat`.

- M5: `items.ron` (items, affixes, sets), `items.rs` (ItemId slotmap, quality roll with
  LootLuck, affixes, durability/wear/repair, history log, can_use by armor type/class, score,
  equip, gear stats into `World::stat`, set bonuses, starter kits), `loot.rs` (boss loot
  tables, master looter (pending loot + `AssignLoot` command, or `auto_loot`), need/greed +
  ninja-looting, loot council with bias + "rigged", DKP + newcomer lock-out, favoritism,
  rival-got-drop, heirlooms to closest kin (relic slot keepsake), bodies left after wipes and
  recovered on the next victory there). `life::kill` now takes `body_in`. Demo: `gm_cli loot`.

## Next
- M6 — Professions: profession levels + passions, mastery perks, level-gap success / crit
  fail (destroyed nodes), recipes from data, quality by margin, dungeon resource tables and
  gathering during runs, work orders. Demo: dungeon run with a miner, then crafting.
  Also add an `expedition.rs` that chains encounters + gathering (needed by M9 too).
  Raid boss still too strong; tune once Emberite plate exists.

## Gotchas
- rustfmt max_width 120 (rustfmt.toml); python/sed replacements must match formatted code.
- `godot --version` (non-headless) can hang on first macOS launch; use `godot --headless`.
- rand 0.10: sampling methods live on `rand::RngExt` (`random_range`, `random_bool`).
