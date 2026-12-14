# Guild Master — project conventions

Offline single-player guild management sim. Design: `game-design-document.md`.
Status and next steps: `PROGRESS.md`. Defaulted design choices: `DECISIONS.md`.

**Knowledge base first.** Before a task, `ls kb/notes/` and `python3 kb/kb.py query "<the task>"` (one query per
area you'll touch; needs `VOYAGE_API_KEY`, otherwise `grep -ril <word> kb/notes/`). When you learn something
non-obvious (a user correction, a gotcha, a pitfall, an approach that worked), write or update a note in
`kb/notes/` in the same commit. Format and rules: `kb/README.md`; `python3 kb/kb.py check` validates (CI runs it).

## Layout
- `crates/gm_sim` — the whole game: rules, state, content loading. Plain Rust library.
- `crates/gm_cli` — headless demos (`cargo run -p gm_cli -- <demo>`), soak tests, tools.
- `crates/gm_godot` — gdext bridge: commands in (JSON), snapshots out (JSON). No game rules.
- `godot/` — Godot 4 project (GDScript presentation only: scenes, UI, camera).
- `data/` — all content and balance numbers as RON files.
- `mods/` — player mod folders (layered over `data/` by id); `example_mods/` — examples.

## Hard rules
1. **`gm_sim` never depends on an engine crate** (godot, gdext, bevy, ...), directly or
   transitively. Enforced by `scripts/check-engine-free.sh` in CI. Godot-facing glue lives
   in `gm_godot` only.
2. **No balance numbers or content in code.** Classes, traits, gods, items, recipes, nodes,
   dungeons, bosses, thoughts, XP / level-gap tables, storyteller params: all in `data/*.ron`.
   Code may reference content by id (e.g. thought `"sibling_died"`); `ContentDb::validate`
   checks that every id the code uses exists.
3. **Determinism.** All randomness goes through `world.rng` (ChaCha8, seeded). Use
   `BTreeMap`/`BTreeSet`/`Vec` for anything iterated; never iterate a `HashMap` in sim logic.
   Same seed + same command log ⇒ same game.
4. **Fixed tick.** The hall steps one in-game minute at a time (`Sim::step_minute`);
   `world.tick` counts hours (hourly/daily systems run as the hour turns). Combat runs its
   own fixed sub-tick (`balance.combat.dt`). The engine never drives game logic with frame
   delta: Godot only interpolates between the last two minutes.
5. **Cross the engine boundary once per frame/tick**, not per entity: Godot calls
   `step`, `send_command`, `snapshot_json`.
6. Every milestone ends with passing tests plus a demo command (`gm_cli`) or runnable scene.

## Commands
- `cargo test --workspace` — all tests
- `cargo clippy --workspace --all-targets -- -D warnings` — lint (CI-enforced)
- `cargo fmt --all` — format
- `cargo run -p gm_cli -- help` — list demos (`day` prints a day at the hall minute by minute)
- `./scripts/check-engine-free.sh` — dependency rule check
- `python3 kb/test_kb.py && python3 kb/kb.py check` — knowledge base tests and note format
- `./scripts/build-godot.sh` — build the gdext library into `godot/bin/`
- `./scripts/smoke-godot.sh` — headless Godot checks (bridge smoke test + full expedition)
- `godot --path godot` — play; `-- --screenshot PATH --frames N` saves a frame and quits
- `cargo run --release -p gm_cli -- balance` — win rates vs bosses (tuning)

## Style
- Plain structs in `slotmap` arenas; no ECS unless profiling demands it.
- Prefer small modules per system (`needs`, `faith`, `combat`, ...) operating on `World`.
- Log player-visible happenings via `World::log` (letters vs. log entries).
- Tests live next to the code (`#[cfg(test)]`) plus `crates/gm_sim/tests/` for soak runs.
