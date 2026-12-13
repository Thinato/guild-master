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

## Design defaults (open questions in the design doc)
- **Time scale:** 1 tick = 1 hour; 21-day seasons, 84-day years; raid week = 7 days; a
  season (and a Divine Tide) is three raid weeks. Children come of age at 16 (~3.7 real
  in-game years of play per decade of age), so generations happen in long playthroughs.
- **Guild master is not a character** (no succession mechanic yet).
- **Resurrection:** never. The only escape is Morrow's Reprieve (CheatDeath effect) which
  must be active before the killing blow.
- **Combat control:** pause-and-order only (focus, pull back, use cooldowns) plus a pre-fight
  plan (interrupter, cooldown timing). No direct unit control.
- **Classes:** warrior, mage, priest, rogue, hunter, shapeshifter, pact caster; 2-3 specs
  each; abilities and gambits per spec in data. No talent trees yet.
- **Respec cost:** 50 gold (data) plus the forced-spec thought/Half-hearted debuff when it
  goes against the character's preference. Preferences never change for now.
- **Profession mastery caps:** none (doc default).
- **Mood scale:** 0-100 with baseline 50 plus thoughts. Breaks below 25/15/5.
- **Spec-unlock prompt:** headless/soak runs set `world.auto_spec` (preferred spec);
  the player chooses otherwise.
- **Loot defaults:** master looter; `world.auto_loot` makes the master looter pick the
  biggest upgrade automatically (headless). Heirlooms go to the closest kin's relic slot
  as a keepsake (affix stats only).
- **Crafters** only pick up work orders they succeed at with >= 75% (data), so rare
  materials aren't gambled by novices unless the player forces it.
- **Expeditions pause the hall clock**; when they return, the world advances
  `expedition_hours` (18h) at once.
- **Guild size:** applicants stop at 24 members (data).
- **Founding members** at or above the spec-unlock level start in their preferred spec;
  later level-ups prompt the player.
- **Raid tuning target** (checked with `gm_cli balance`): Ashmaw beats starter-geared raids
  and about half of level-18 raids with dungeon + Emberite gear; ~70-80% at level 20.
- **Hall:** rooms sit on a 44x32 grid; a new game starts with ten tier-0 rooms and a small
  supply stock. An activity whose room is missing restores needs at half rate. Crafting
  requires a station room (cooking: dining hall; smithing etc.: workshop; alchemy: alchemy
  lab, not built at start); the station's tier caps quality.
- **Wages:** 8 gold/member/week by default; members expect 0.8 x level. Missing payroll
  gives everyone "The guild didn't pay me -10".
- **Supplies:** default packing is one stew, flask, bandage and repair kit per member;
  stew and flasks are consumed at departure for a one-day buff, bandages and kits only when
  needed, leftovers come home.
- **Save format:** RON (it handles the world's struct-keyed maps) compressed with deflate
  (`flate2`), behind a `GMSAVE` + version header. Only format 1 exists; newer is refused.
- **Saves and mods:** a save records its mod list and refuses to load under another, rather
  than guessing.
- **Commitment mode:** one autosaved slot (daily and after every expedition), no manual
  save/load buttons. Reload mode: autosave plus one manual slot.
- **Mod merging:** by id for every list; a mod's balance.ron replaces the whole file
  (partial balance patches would need untyped merging — not worth it yet). Godot loads
  mods from `<repo>/mods/*` and `user://mods/*`; the example ships in `example_mods/` so
  it isn't on by default.

## Living hall and dungeon maps (after the first play-test)
- **Pacing:** the sim still ticks one in-game hour at a time; the Godot clock runs 1x at
  35 real seconds per hour (a day is about 14 minutes) with 3x / 10x / 40x. People walk at a
  real pace (1.4 m/s, scaled with the speed button) to where the sim puts them.
- **Places (`places.rs`):** rooms list furniture rows in `rooms.ron`; furniture kinds have
  fixed footprints and spots (bed, four seats per table, two per bench, kneeling spots at
  the altar, a work spot at each station, a dummy spot, five around the hearth, cribs).
  Every hour each member at home gets a `Doing` (text, position, pose, company). Seats
  within 0.8 m of the north, west or east wall are window seats (windows are drawn on those
  walls). Placement uses a hash of id and hour, not the world RNG.
- **Meals:** three a day now (breakfast, lunch, supper; supper replaced one socialize hour;
  meals restore a little social need). Seat choice is greedy in a per-meal order: liked
  tablemates (opinion), a window for Daydreamers, solitude for Loners; others leave a loner
  alone unless they're friends. Reactions are short memories (6 in-game hours): shared a
  meal with their partner or best friend present at the meal, couldn't sit with them, window
  seat / none, a rival beside them, ate in peace / crowded table, ate standing. Any upset
  means eating 0.8x, unless already hungry. Tablemates gain a little opinion.
- **Beds:** a sleeper without a free bed sleeps on the floor (rest 0.6x, a memory -5).
  The starting barracks has 14 beds, so a growing guild needs a second one.
- **Home gathering:** gathering professions now get default work priorities (after
  crafting). Idle hours go to wild sites around the hall (`rooms.ron` wilds: deer trail,
  mushroom glade, fishing pond, old quarry), each with a daily harvest cap. Venison and fish
  cook into hearty stew. Nothing to do at all = chores.
- **A new game starts at 06:00** (`calendar.start_hour`), just before breakfast.
- **Dungeons are maps** (`dungeons.ron` rooms with positions, links, enemies, nodes, gold
  caches, hints). The route to the goal (the boss room; shortest path) must be cleared;
  avoidable enemies can be sneaked past (45% + 20% per rogue, max 90%). Side branches are
  weighed by the leader: loot = average cache gold + value of nodes someone in the party
  can gather; harm = a mock fight on a copy of the world (health lost + 0.5 per downed + 3
  for a loss) with +/-30% judgement noise, worth 150 gold per point. Greedy x3 loot,
  cautious x2.5 harm, reckless takes any fight, steady weighs them evenly. The default
  leader is the highest level; the planner lets you pick. Units heal fully between fights
  (as before). Each room entered adds an hour to the time away.
- **Old saves** load (new world fields default), except one saved mid-expedition from
  before the map change.

## 3D models (the user chose asset packs + Blender)
- **KayKit packs (CC0)** from the official KayKit-Game-Assets GitHub repos, curated into
  `godot/assets/kaykit/` (licenses alongside): adventurer characters (76 animations), skeleton
  enemies, Dungeon Remastered tiles/walls/props, Furniture Bits. Classes map to the five
  adventurer models (`models.gd` CLASS_MODEL); a class-colored disc under each person keeps
  shared models apart. Everything is scaled 0.7 m per KayKit unit; furniture is fitted to the
  sim's footprints.
- **Enemy looks are data** (`enemies.ron` `look: (model, scale, tint)`, presentation only),
  so mods can restyle enemies. A model name resolves to `res://assets/models/NAME.glb` (custom)
  or a KayKit character.
- **Custom models** come from `tools/blender/make_models.py` (headless Blender, deterministic,
  flat-shaded low-poly): Wyrm (Ashmaw), Anvil, Stove, Cauldron, TrainingDummy, Hearth, Pine,
  Deer, Rock. Every model use falls back to the old primitives when a file is missing.
- **Blender MCP** is registered for interactive sessions; batch modeling uses the script.

