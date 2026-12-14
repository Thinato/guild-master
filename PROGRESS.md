# Progress

## Current milestone
M11 done — all design-doc milestones (M0-M11) complete.
**Status (2026-12-14): play-test 2 feedback addressed: the hall lives minute by minute
(RimWorld-style: real positions, walking with pathfinding, need-driven jobs, pause freezes
everything; see "Play-test 2" below). All four approved phases done; waiting for the user's
next play-test. Knowledge base in `kb/` (read it first; see CLAUDE.md).**

## Resume checklist (after compaction)
1. Read PROGRESS.md (this), DECISIONS.md, CLAUDE.md; `git status --short --branch`.
2. Verify everything still passes:
   `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
   then `./scripts/smoke-godot.sh` (rebuilds the bridge; 3 headless Godot runs).
3. See the game: `godot --path godot -- --screenshot /tmp/x.png --frames 120` (skips the
   menu), add `--tab N` (0 Character, 1 Guild, 2 Hall, 3 Work, 4 Memorial), `--room ID`,
   `--planner furnace_lair`, `--autoplay ember_mines [--fast] [--seed N]`, `--menu`,
   `--hours N` (advance the clock first), `--speed 0-4`, `--cam X,Z,DIST` (zoom in). View
   the PNG with the Read tool. `--menu-new` / `--smoke` / `--quit-when-done` are headless tests.
4. Headless tools: `cargo run --release -p gm_cli -- help` (mood, soak, faith, combat,
   loot, craft, story, balance, slice, hall, saves, day). `day [--days N] [--seed N]` prints
   a day at the hall: a line each time someone starts doing something new.

## Code map
- `crates/gm_sim/src/`: `sim.rs` (Sim facade, Command enum, tick, step/run expedition),
  `world.rs` (all state), `content.rs` (defs, layered loader, validate), `ids.rs` (thought/
  effect ids used in code), `mood.rs`, `levels.rs`, `specs.rs`, `relations.rs`, `social.rs`,
  `life.rs` (births/deaths/grief/funerals), `faith.rs` (favor, tides), `combat.rs` (Battle +
  resolve), `injury.rs`, `items.rs`, `loot.rs`, `professions.rs`, `expedition.rs`,
  `storyteller.rs` (events, rivals, mental breaks), `hall.rs` (rooms, wages, supplies),
  `places.rs` (furniture and the spots on it), `agents.rs` (life minute by minute: jobs,
  walking, needs, meals, chats, hauling), `nav.rs` (walking grid, A*, doorways),
  `snapshot.rs` (JSON view for Godot), `save.rs`.
- `crates/gm_godot/src/lib.rs`: `GuildSim` RefCounted bridge.
- `godot/scripts/`: `main.gd` (controller, args, autosave), `menu.gd`, `hall.gd` (3D hall),
  `ui.gd` (panels/tabs), `planner.gd` (expedition planner), `dungeon.gd` (combat view).
- `data/*.ron` content + balance; `mods/`, `example_mods/`.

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

- M9: `planner.gd` (destination, roster checkboxes, suggest party, gatherer per node,
  interrupter, cooldown timing), `dungeon.gd` (arena, units with HP bars, hazards, casting
  labels, party frames, pause/speed, focus by click, cooldowns, pull back), report panel on
  return (`world.last_expedition_log`), forge orders + vault equip + repairs in the Guild
  tab. Balance pass (`gm_cli balance`): mana scales with level, Ulgrin 9.5k hp, Ashmaw 62k,
  kill XP 4/level, starting levels 10-15, founders start in their preferred spec.
  `gm_cli slice` plays the loop headless; `tests/slice.rs` asserts it; PLAYING.md written.

- M10: `data/rooms.ron` (grid, starting layout, 11 room kinds with tiers: activities,
  stations, quality ceilings, storehouse capacity/spoilage, impressiveness thoughts).
  `hall.rs`: build / upgrade / demolish / move with overlap + bounds + gold/material costs,
  need restoration scaled by room tier (missing room = 0.5x + "no proper room" thought),
  temple scales prayer favor, training yard scales training XP, infirmary scales medicine,
  crafting needs a station room and is capped at its quality ceiling, storehouse cap per
  material + spoilage (weekly summary), stockpile alerts (deduped by short-item set),
  weekly wages vs expected (unpaid/underpaid/paid well), expedition packing (food/flask
  effects per member, bandages halve a downed ally's death chance, repair kits between
  fights, leftovers return home). New supply content: emberroot + mushroom nodes, stew,
  fire ward flask, bandages (linen from caravans). Snapshot `hall` (rooms, catalog, work
  grid, packing, wage, capacity). Godot: rooms rendered from data, room picking, build mode
  with ghost placement, Hall tab (room details, upgrade/demolish, build catalog, wage,
  packing), Work tab (priority grid; panel widens). Demo: `gm_cli hall`.

- M11: `save.rs` — `GMSAVE` magic + u32 format version header, deflate-compressed RON of
  `SaveFile` (version, game version, mods, date, World); newer formats refused; world
  validated against loaded content; mod set must match; atomic write (tmp + rename);
  `Sim::save_to` / `Sim::load_from`; save mode (Commitment / ReloadAnytime) in `NewGame` and
  `World`. Saved games continue identically (test, incl. mid-battle). ron `integer128`
  feature needed for the ChaCha RNG state. Content loading is layered (`Layer`,
  `from_layers`, `with_mods`, `dir_layer`, `mod_dirs_in`): list files merge by id, items/
  rooms per list, names append, balance replaced whole; `content.mods` names the stack.
  `example_mods/wyrm_of_legend`, `mods/README.md`. gm_cli `--mod DIR` + `saves` demo.
  Bridge: `new_game(seed, teller, name, commitment, mod_roots)`, `save_game`, `load_game`,
  `is_commitment`, `mods_json`. Godot: start menu (`menu.gd`), daily + post-expedition
  autosave (commitment -> one slot), Save/Load buttons in reload mode, mods from
  `<repo>/mods` and `user://mods`; smoke test covers save/load and the menu path.

- Play-test 1 (user feedback: time too fast, show what everyone does, eating together with
  seating preferences, linear explorable dungeons with leaders who choose fights and loot):
  - Clock: 1x = 35 s per in-game hour (~14 min/day), speeds 3x/10x/40x; people walk at a
    real pace; day/night lighting.
  - `places.rs` + furniture in `rooms.ron`: beds, tables (window seats), benches, altar,
    anvils/workbenches/stove/cauldrons, dummies, hearth, cribs, crates, shelves; every member
    at home has a `Doing` (text, position, pose, company) each hour, shown in 3D (lying in
    bed, seated, kneeling, working, sparring, gathering) and in the Character tab.
  - Meal seating with preferences and reactions (favorite person, window, rivals, loners),
    eating less when upset; three meals a day; floor sleeping when beds run out.
  - Wilds around the hall (deer trail, mushroom glade, pond, quarry) worked by gatherers
    when there's no crafting; venison/fish stew recipes; chores.
  - Dungeons as maps of rooms and passages; party walks them; route rooms must be cleared
    (or sneaked past if avoidable); side branches weighed by the leader (greedy / cautious /
    reckless / steady) using a mock fight for harm vs. loot; caches, nodes in rooms; planner
    picks the leader; dungeon view shows the map, waiting enemies, nodes, caches, walking
    column, fights in place, camera follows.
  - gm_cli slice raid gate raised to avg level 20 (more trash XP now arrives before gear).

- Play-test 2 (user: "everything seems turn based... if I pause they keep moving... I want
  RimWorld"): the hall steps one in-game minute at a time; `world.tick` still counts hours.
  - `agents.rs`: per person a position, path and job; jobs chosen by urgent needs, then the
    hour's schedule, then work priorities; free hours are one need-driven block (pray /
    keep company / relax or stroll); needs drain per minute and refill only while doing the
    job; work credited every 60 worked minutes; gatherers carry their haul to the storehouse;
    meals pick seats on setting off and react on sitting down; conversations start between
    free people within 8 m (the second walks over).
  - `nav.rs`: half-metre grid, furniture blocks, walls with a doorway mid-wall (`rooms.ron`
    `door`), weighted A* + smoothing + path cache.
  - Godot: `advance_minutes` + `people_json` each minute; people glide between the last two
    minutes (paused = frozen, animations too); run cycle; clock shows minutes; doorways drawn.
  - `gm_cli day` demo. Old saves still load (people settle in on load).
  - Balance check vs the hourly build (seeds 1-6 slice): raid wins 44 vs 49, crafting ~10%
    lower (walking to stations), same survival; day-30 mood ~37 vs ~34 (free time now goes
    to the neediest need). Work recognition 0.006/h. Spoilage/overflow of wild haul is as
    before (pre-existing). `profile.dev` optimizes gm_sim: the debug soak test takes ~30 s.
  - Detail panel's "doing" line and the top-bar clock update every minute; carriers show a
    sack.

## Next (beyond the design doc's milestones)
- 3D models (user chose asset packs + Blender): KayKit CC0 packs in `godot/assets/kaykit/`
  (animated adventurers per class, skeleton enemies, dungeon + furniture props), custom
  low-poly models from `tools/blender/make_models.py` (Blender 5.3 via Homebrew, headless) in
  `godot/assets/models/` (Wyrm, Anvil, Stove, Cauldron, TrainingDummy, Hearth, Pine, Deer,
  Rock). `godot/scripts/models.gd` loads/fits/animates them with primitive fallbacks. Enemy
  `look` in `enemies.ron`. Blender MCP server registered in Claude Code (local scope) and the
  add-on installed; it needs Blender running with "Start MCP Server" clicked, and a new
  Claude session to expose its tools.
- Ideas next: more custom models (golems, imps, a proper dungeon boss), animated wyrm,
  per-class weapons/props, room-specific decor (banners, rugs, candles).
- Hand-test the full game; UI polish (master-looter assignment, officer roles).
- Difficulty presets (death chances etc. as a data-defined preset picked in the menu).
- Scripting for mods (Lua/Rhai is an open question in the doc).
- Save migrations once SAVE_VERSION moves past 1.

## Gotchas
- Blender: `/Applications/Blender.app/Contents/MacOS/Blender --background --factory-startup
  --python tools/blender/make_models.py` (Blender 5.3; the glTF exporter maps Z-up to Y-up,
  helpers in the script take game axes). Preview models in Godot with a throwaway
  `extends SceneTree` script run via `godot --path godot -s script.gd` (non-headless, save
  `get_root().get_texture().get_image()`).
- KayKit models face +Z; `models.gd` rotates them by PI. Commit Godot `.import` files (Godot's
  recommendation); `godot/.godot/` stays ignored.
- `models.gd` figure scale: characters 0.8 x 0.7 m/unit, children 0.5; `prop()` fits a model
  to the sim's furniture footprint.
- My multi-edit python scripts abort at the first non-matching snippet (rustfmt reflows
  code); always check which edits landed before moving on. `git mv -k` silently skips
  untracked files.
- GDScript: `var x := dict["k"] * 2` can't infer a type; write `var x: float = ...`.
- ron needs the `integer128` feature (ChaCha RNG state in saves).
- The hall is a debug build unless you run `./scripts/build-godot.sh release` (smoke-godot.sh
  builds debug). Play and screenshot with the release build: the minute sim is much slower in
  debug.
- Test runs must not autosave: main.gd `testing` flag guards `_autosave`.
- Godot: run `godot --headless --path godot --import` after adding scripts; macOS has no
  `timeout`, use `perl -e 'alarm 120; exec @ARGV' godot ...`. JSON numbers come back as
  floats in GDScript: always `int(id)` before sending ids in commands.
- GDScript: a func returning Dictionary-or-null gets inferred as null; return `{}` instead.
- rustfmt max_width 120 (rustfmt.toml); python/sed replacements must match formatted code.
- `godot --version` (non-headless) can hang on first macOS launch; use `godot --headless`.
- rand 0.10: sampling methods live on `rand::RngExt` (`random_range`, `random_bool`).
