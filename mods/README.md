# Mods

A mod is a folder of RON files with the same names as the ones in `data/`. Put mod
folders here (or in Godot's `user://mods/`). They load in folder-name order on top of the
base game.

- **List files** (`traits.ron`, `enemies.ron`, `gods.ron`, ...): an entry with an existing
  `id` replaces it; a new `id` is added. Include only the entries you change.
- **`items.ron` / `rooms.ron`:** same, per list (`items`, `affixes`, `sets`, `rooms`); a mod
  may also set `grid` or `start` in `rooms.ron`.
- **`names.ron`:** names are added to the pools.
- **`balance.ron`:** replaces the whole balance file; copy `data/balance.ron` and edit.
- **`mod.ron`** (optional): `(name: "...", version: "...", description: "...")`.

Everything is validated after loading, so a typo'd id is reported, not a crash. Saves
record which mods they were made with and refuse to load under a different set.

An example lives in `example_mods/wyrm_of_legend`. To play with it, copy that folder into
`mods/`. To try it headless: `cargo run --release -p gm_cli -- combat --mod example_mods/wyrm_of_legend`
