//! M11 demo: versioned compressed saves, deterministic continuation, commitment mode, mods.

use gm_sim::save::{self, SaveMode};
use gm_sim::{NewGame, Sim};

use crate::Args;

pub fn saves_demo(args: &Args) {
    let content = crate::content(args);
    println!(
        "== Content: base game{} ==",
        if content.mods.is_empty() { String::new() } else { format!(" + {}", content.mods.join(", ")) }
    );
    println!("  Ashmaw here: {} ({} hp)", content.enemies["ashmaw"].name, content.enemies["ashmaw"].hp);
    let opts = NewGame { seed: args.seed, save_mode: SaveMode::Commitment, ..Default::default() };
    let mut a = Sim::new(content.clone(), &opts);
    a.world.auto_loot = true;
    a.run_days(40);
    let dir = std::env::temp_dir().join("guild_master_demo");
    let path = dir.join("commitment.sav");
    a.save_to(&path).expect("save");
    let bytes = std::fs::read(&path).unwrap();
    println!("\n== Saved {} ({:?} mode) ==", a.date_string(), a.world.save_mode);
    println!(
        "  {} — {} bytes compressed, format v{}",
        path.display(),
        bytes.len(),
        save::read_header(&bytes).unwrap().version
    );

    let mut b = Sim::load_from(content.clone(), &path).expect("load");
    println!(
        "  Loaded: {} members, {} gold, {} log entries.",
        b.world.active_ids().len(),
        b.world.gold,
        b.world.log.len()
    );
    a.run_days(60);
    b.run_days(60);
    let same = a.world.log.iter().map(|e| &e.text).eq(b.world.log.iter().map(|e| &e.text));
    println!("\n== 60 more days in both copies ==");
    println!("  Logs identical: {same} ({} entries). Same seed + same state = same story.", a.world.log.len());
    for e in b.world.log.iter().rev().filter(|e| e.letter).take(3) {
        println!("  {}", e.text.lines().next().unwrap_or_default());
    }
    if content.mods.is_empty() {
        let modded = gm_sim::ContentDb::with_mods(&[std::path::PathBuf::from("example_mods/wyrm_of_legend")]);
        if let Ok(m) = modded {
            match Sim::load_from(std::sync::Arc::new(m), &path) {
                Ok(_) => println!("\n  (unexpected) loaded under different mods"),
                Err(e) => println!("\n== Loading the same save with a mod enabled ==\n  refused: {e}"),
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}
