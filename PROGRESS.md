# Progress

## Current milestone
M4 — Combat (next)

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

## Next
- M4 — Combat: headless real-time party vs scripted boss, gambit priority rules, injuries,
  wipes, deaths (uses `life::kill` with killer for vengeance; CheatDeath stat from Morrow's
  Reprieve must save a life once). Also: duels should injure the loser (`social::duel`).
  Combat deeds: Heal, Kill, KillBoss, KillUndead, ChargeFirst, Retreat, LeaveWounded.

## Gotchas
- rustfmt max_width 120 (rustfmt.toml); python/sed replacements must match formatted code.
- `godot --version` (non-headless) can hang on first macOS launch; use `godot --headless`.
- rand 0.10: sampling methods live on `rand::RngExt` (`random_range`, `random_bool`).
