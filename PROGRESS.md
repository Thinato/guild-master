# Progress

## Current milestone
M3 — Faith (next)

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

## Next
- M3 — Faith: pantheon from data, favor, deeds, blessings, wrath, Divine Tides + omens.
  Hook points to add: faith friction in `social::interact` argument chance, duel deed,
  `life::kill` -> Morrow/vengeance, `life::hold_funeral` -> Morrow favor.
- M4 must make duels injure the loser (`social::duel`).

## Gotchas
- rustfmt max_width 120 (rustfmt.toml); python/sed replacements must match formatted code.
- `godot --version` (non-headless) can hang on first macOS launch; use `godot --headless`.
- rand 0.10: sampling methods live on `rand::RngExt` (`random_range`, `random_bool`).
