# Playing Guild Master (vertical slice)

## Requirements
- Rust 1.94+ (`rustup`), tested with 1.96.
- Godot 4.7 or newer (tested with 4.8 stable; `brew install --cask godot` on macOS).

## Build and run
```sh
./scripts/build-godot.sh          # builds crates/gm_godot and copies it to godot/bin/
godot --path godot                # play
```
The first launch imports the project (a few seconds). The start menu picks the guild name,
storyteller, save mode and world seed, or continues a save. To open it in the editor instead:
`godot -e --path godot`, then press F5.

Headless checks (no window): `./scripts/smoke-godot.sh` runs the bridge smoke test and a
full expedition through the planner and dungeon screens. It expects `godot` on your PATH and
`perl` (used as a timeout), and writes logs to `/tmp/gm_smoke.log` and `/tmp/gm_autoplay.log`.

## What you're looking at
**The guild hall.** Your 12 members live on a daily schedule: sleeping in the barracks,
eating, working in the workshop, training, praying in the temple, socializing in the common
room. Injured members lie in the infirmary, children grow up in the nursery, and the fallen
get a gravestone in the memorial hall.

- **Top bar:** date, gold, storyteller, game speed (Pause / 1x / 2x / 3x; Space toggles
  pause), the expedition planner, the loot policy, and the current Divine Tide.
- **Roster (left):** everyone with level, class, spec and mood. Click a name, or click a
  person in the hall.
- **Character tab (right):** thoughts and their mood values, needs, relationships, gear,
  professions, injuries, blessings, and vendettas. At level 10+ you can pick a spec;
  the one marked * is the one they want. Forcing another spec makes them resentful and
  "Half-hearted" for about 30 days.
- **Guild tab:** queue workshop orders (crafters with enough skill take them during work
  hours), equip vault gear, pay for repairs, read the stockpile, omens (patch notes from the
  gods), and the realm progress race against rival guilds.
- **Hall tab:** click a room in the hall to inspect it (what it's used for, stations and
  their quality ceiling), upgrade or demolish it. Pick a room from the build list, then
  click a spot in the hall (right-click cancels). Set the weekly wage and what each party
  member packs for expeditions (stew and flasks give a buff, bandages save the downed,
  repair kits fix gear between fights). The storehouse limits how much of each material you
  can keep, and herbs and food spoil.
- **Work tab:** the work grid — each cell shows skill level and priority; click to cycle
  priority (1 first … 4 last, - never). Burning passions are orange.
- **Memorial tab:** the fallen. Holding a funeral softens grief and pleases Morrow.
- **Log (bottom):** everything that happened; letters (important events) are highlighted
  and pop up as toasts.

## The loop
1. **Plan expedition…** Pick the **Ember Mines** (5 players, level 14 dungeon). "Suggest a
   party" brings a tank, a healer and your best miner. Assign gatherers per resource node:
   the **Emberite vein** is mining level 60. A low-level miner will probably fail and may
   destroy it until the weekly reset. Pick an interrupter and when to use cooldowns.
2. **In the dungeon** the fight runs in real time. Pause with Space, change speed, click an
   enemy to focus it, hit **Use cooldowns!** or **Pull back**. Mood, traits and who likes
   whom decide how well people execute: friends cover for mistakes, rivals get blamed,
   cowards flee, hotheads pull early.
3. **Back home** read the report. Queue **Emberite Plate / Helm / Charm** in the Guild tab;
   your smith forges them (quality depends on their skill margin, and items are signed).
   Use **Equip vault gear**.
4. When your best ten are around level 18–20 with fire-resistant gear, take 8–10 people to
   **The Furnace Lair** and fight **Ashmaw, the Furnace Wyrm** (raid boss, weekly
   lockout). Interrupt Molten Torrent, stay out of magma pools.

Deaths are permanent. A downed member can die after the fight (much more likely on a
wipe); their kin grieve ("My sibling X died −30"), may swear vengeance on the boss, and
inherit an heirloom. A body left after a wipe keeps its gear until a later victory there
brings it home.

## Saves and mods
- **Reload anytime:** the game autosaves every in-game day and after expeditions; **Save**
  / **Load** in the top bar use one manual slot.
- **Commitment:** one save, kept up to date automatically, no manual save or load. Every
  death sticks.
- Saves live in Godot's user folder (`~/Library/Application Support/Godot/app_userdata/
  Guild Master/saves` on macOS).
- **Mods:** drop mod folders into `mods/` (or the user folder's `mods/`). See
  `mods/README.md`; an example is in `example_mods/wyrm_of_legend`. A save only loads with
  the mods it was made with.

## Headless demos (no Godot needed)
```sh
cargo run --release -p gm_cli -- help
cargo run --release -p gm_cli -- slice      # the whole vertical slice, played by a bot
cargo run --release -p gm_cli -- combat     # text combat log
cargo run --release -p gm_cli -- story --storyteller trickster
```
Useful flags: `--seed N`, `--days N`, `--data DIR` (load content from a folder of RON files),
`--mod DIR` (layer a mod; repeatable). `gm_cli saves` shows saving, loading and mods.
All content and balance numbers live in `data/*.ron`.
