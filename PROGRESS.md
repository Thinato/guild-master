# Progress

## Current milestone
M9 — Expeditions in 3D (next)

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

- M6: `professions.ron` (13 professions, perks), `materials.ron`, `nodes.ron`, `recipes.ron`,
  dungeon resource tables (`dungeons.ron` nodes with "after encounter"). `professions.rs`:
  ProfSkill (level/xp/passion incl. Averse), level-gap odds + crit fail, XP by gap (none 20+
  below), passion XP + work thoughts, perks per profession (`prof_stat`), gathering (yield /
  rare finds by margin), crafting (inputs consumed, quality by margin + CraftQuality, signed
  "Forged by", renown, risky injuries), work orders (Count / UntilStock, reservation,
  min success 0.75), smiths repair gear, medicine (death chance in combat, infirmary speed),
  random skills + founding specialists (miner 52-62, smith 50-60, medic). `expedition.rs`:
  steppable `Expedition` (validate party/lockout/laid up, party thoughts, fight -> resolve ->
  gather -> next, destroyed nodes until weekly reset, raid lockouts, haul to stockpile).
  `Sim`: tick pauses during expeditions; `step_expedition`, `run_expedition`; commands
  SetWorkPriority, AddWorkOrder, CancelWorkOrder, EquipItem, StartExpedition, CombatOrder.
  Demo: `gm_cli craft`.

- M7: `storytellers.ron` (Chronicler, Hearth-Keeper, Trickster), `events.ron` (15 events
  across World/Divine/Social/Economic/Home), `rivals.ron` (3 NPC guilds). `storyteller.rs`:
  threat budget (base + per day + wealth - recent losses, randomness), calm after major
  events, cooldowns, understaffed applicant boost + max guild size; events: applicant
  (incl. relatives), proposal, feud (-> duel), poach, festival, plague (fever), world boss,
  prophet (conversion), miracle, caravan (sell vault/gems, buy ore), shortage, price crash,
  fire, theft, monster incursion (real battle at home). Rivals grow, claim realm firsts,
  feed `npc_worship` (tides). Player boss kills -> realm first. Mental breaks hourly:
  minor = sulk (Activity::Sulking, can't join expeditions), major = duel or loot tantrum,
  extreme = quit or defect (QuitChance/loyal). `NewGame` has `storyteller`, `guild_name`.
  Placeholder `life::applicants` removed. Demo: `gm_cli story [--storyteller ID]`.

- M8: `snapshot.rs` (serializable Snapshot: members/children/fallen with thoughts, needs,
  relations, gear, skills; log; tide/omen; stockpile; work orders; dungeons + nodes;
  expedition with battle units/hazards/events; pending loot; rivals). `gm_godot`: `GuildSim`
  (RefCounted) with new_game, advance_hours, step_expedition, in_expedition, combat_dt,
  send_command(json), snapshot_json, storytellers_json. `scripts/build-godot.sh` copies the
  dylib to `godot/bin/`. Godot project `godot/`: `main.gd` (controller, time pacing, camera,
  picking, `--smoke` headless test, `--screenshot PATH --frames N`), `hall.gd` (rooms,
  capsule people walking to their activity's room, gravestones), `ui.gd` (top bar, speed,
  loot policy, roster, character/guild/memorial tabs, spec buttons, funerals, log, toasts).
  Verified: `godot --headless --path godot -- --smoke` passes; screenshot looks right.

## Next
- M9 — Expeditions in 3D: `godot/scripts/planner.gd` (dungeon pick, party select, gatherer
  per node, interrupter, cooldown timing, start), `godot/scripts/dungeon.gd` (arena view:
  units + HP bars, hazards, casting bar, pause/speed, orders: click enemy = focus, pull
  back, cooldowns; results). main.gd already `load()`s both and has `_enter_dungeon`/
  `_leave_dungeon`. Then tune Ashmaw so a level ~18-20 raid with Emberite plate can win,
  and make sure a death -> grieving sibling is visible in 3D (vertical slice).
- Then PLAYING.md + final summary.

## Gotchas
- Godot: run `godot --headless --path godot --import` after adding scripts; macOS has no
  `timeout`, use `perl -e 'alarm 120; exec @ARGV' godot ...`. JSON numbers come back as
  floats in GDScript: always `int(id)` before sending ids in commands.
- GDScript: a func returning Dictionary-or-null gets inferred as null; return `{}` instead.
- rustfmt max_width 120 (rustfmt.toml); python/sed replacements must match formatted code.
- `godot --version` (non-headless) can hang on first macOS launch; use `godot --headless`.
- rand 0.10: sampling methods live on `rand::RngExt` (`random_range`, `random_bool`).
