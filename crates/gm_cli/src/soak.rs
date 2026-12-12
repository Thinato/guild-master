//! M2 demo: a multi-year soak run that produces families and deaths.

use gm_sim::character::LifeStatus;
use gm_sim::world::LogCategory;
use gm_sim::{NewGame, Sim, calendar};

use crate::Args;

pub fn soak_demo(args: &Args) {
    let years = if args.days == 0 { 10 } else { args.days.div_ceil(84) };
    let mut sim = Sim::new(crate::content(args), &NewGame { seed: args.seed, ..Default::default() });
    sim.world.auto_spec = true;
    let content = sim.content.clone();
    let per_year = calendar::days_per_year(&content.balance.calendar) as u64;
    println!("== Guild Master soak: {years} years (seed {}) ==", args.seed);
    let mut seen = 0;
    for year in 1..=years {
        sim.run_days(per_year);
        println!("\n--- Year {year} ({}) ---", sim.date_string());
        for e in &sim.world.log[seen..] {
            let show = args.verbose
                || e.letter && matches!(e.category, LogCategory::Family | LogCategory::Death | LogCategory::Social);
            if show {
                println!("  [{}] {}", calendar::format(&content.balance.calendar, e.tick), e.text);
            }
        }
        seen = sim.world.log.len();
        let count = |f: fn(&LifeStatus) -> bool| sim.world.chars.values().filter(|c| f(&c.status)).count();
        let active = count(|s| *s == LifeStatus::Active);
        let kids = count(|s| *s == LifeStatus::Child);
        let dead = count(|s| matches!(s, LifeStatus::Dead { .. }));
        let mean_mood =
            sim.world.chars.values().filter(|c| c.is_active()).map(|c| c.mood).sum::<f32>() / active.max(1) as f32;
        println!("  members {active}, children {kids}, fallen {dead}, mean mood {mean_mood:.1}");
    }
    println!("\n== Families ==");
    let mut families: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
    for c in sim.world.chars.values() {
        let tag = match &c.status {
            LifeStatus::Dead { .. } => " †",
            LifeStatus::Child => " (child)",
            LifeStatus::Departed { .. } => " (left)",
            LifeStatus::Active => "",
        };
        families.entry(&c.family_name).or_default().push(format!("{}{tag}", c.name));
    }
    for (fam, members) in families.iter().filter(|(_, m)| m.len() > 1) {
        println!("  {fam}: {}", members.join(", "));
    }
}
