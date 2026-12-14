//! Headless demos for Guild Master. `gm_cli help` lists them.

use std::sync::Arc;

use gm_sim::ContentDb;

mod balance;
mod combat;
mod crafting;
mod day;
mod faith;
mod hall;
mod loot;
mod people;
mod saves;
mod slice;
mod soak;
mod story;

pub struct Args {
    pub seed: u64,
    pub days: u64,
    pub data: Option<String>,
    pub verbose: bool,
    pub storyteller: Option<String>,
    pub mods: Vec<String>,
}

fn parse_args(rest: &[String]) -> Result<Args, String> {
    let mut a = Args { seed: 7, days: 0, data: None, verbose: false, storyteller: None, mods: Vec::new() };
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--seed" => a.seed = val()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--days" => a.days = val()?.parse().map_err(|e| format!("--days: {e}"))?,
            "--data" => a.data = Some(val()?),
            "--storyteller" => a.storyteller = Some(val()?),
            "--mod" => a.mods.push(val()?),
            "-v" | "--verbose" => a.verbose = true,
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(a)
}

pub fn content(args: &Args) -> Arc<ContentDb> {
    let loaded = match &args.data {
        Some(dir) => ContentDb::load_dir(std::path::Path::new(dir)),
        None if !args.mods.is_empty() => {
            ContentDb::with_mods(&args.mods.iter().map(std::path::PathBuf::from).collect::<Vec<_>>())
        }
        None => Ok(ContentDb::builtin()),
    };
    Arc::new(loaded.unwrap_or_else(|e| {
        eprintln!("content error:\n{e}");
        std::process::exit(2)
    }))
}

const HELP: &str = "\
gm_cli <demo> [--seed N] [--days N] [--data DIR] [--mod DIR]... [--storyteller ID] [-v]

demos:
  mood      M1: simulate 30 days of guild life and print mood logs
  soak      M2: 10-year soak run producing families, births and deaths (--days to shorten)
  faith     M3: a year of favor, blessings, wrath and Divine Tides (patch notes)
  combat    M4: text combat log — dungeon boss (5) and raid boss (10), then the aftermath
  loot      M5: the four loot policies, their drama, and an heirloom
  craft     M6: a dungeon run with a miner, then forging gear from the haul
  story     M7: half a year under a storyteller (chronicler | hearth_keeper | trickster)
  balance   tuning: win rates vs each boss by level and gear
  slice     the vertical slice played by an automated guild master (dungeon -> forge -> raid)
  day       a day at the hall minute by minute: who starts doing what, when (--days N to skip ahead)
  hall      M10: rooms, stations, upgrades, spoilage, wages and packed supplies
  saves     M11: save, load and keep playing identically; commitment mode; mods
  help      this text
";

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let demo = argv.first().map(String::as_str).unwrap_or("help");
    let args = match parse_args(argv.get(1..).unwrap_or(&[])) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}\n\n{HELP}");
            std::process::exit(2);
        }
    };
    match demo {
        "mood" => people::mood_demo(&args),
        "soak" => soak::soak_demo(&args),
        "faith" => faith::faith_demo(&args),
        "combat" => combat::combat_demo(&args),
        "loot" => loot::loot_demo(&args),
        "craft" => crafting::crafting_demo(&args),
        "story" => story::story_demo(&args),
        "balance" => balance::balance_demo(&args),
        "slice" => slice::slice_demo(&args),
        "hall" => hall::hall_demo(&args),
        "day" => day::day_demo(&args),
        "saves" => saves::saves_demo(&args),
        _ => print!("{HELP}"),
    }
}
