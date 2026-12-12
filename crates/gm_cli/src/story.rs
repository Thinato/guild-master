//! M7 demo: half a year under a storyteller — events, rival guilds, mental breaks.

use gm_sim::world::LogCategory;
use gm_sim::{NewGame, Sim, calendar};

use crate::Args;

pub fn story_demo(args: &Args) {
    let days = if args.days == 0 { 168 } else { args.days };
    let st = args.storyteller.clone().unwrap_or_else(|| "chronicler".into());
    let opts = NewGame { seed: args.seed, storyteller: st.clone(), ..Default::default() };
    let mut sim = Sim::new(crate::content(args), &opts);
    sim.world.auto_spec = true;
    sim.world.auto_loot = true;
    let content = sim.content.clone();
    let def = &content.storytellers[&sim.world.story.storyteller];
    println!("== {} — {} ({days} days, seed {}) ==", def.name, def.desc, args.seed);
    let mut seen = 0;
    for _ in 0..days {
        sim.run_days(1);
        for e in sim.world.log[seen..].iter().filter(|e| e.letter && !matches!(e.category, LogCategory::Level)) {
            let tag = format!("{:?}", e.category);
            let first_line = e.text.lines().next().unwrap_or_default();
            println!("[{}] {:<7} {first_line}", calendar::format(&content.balance.calendar, e.tick), tag);
        }
        seen = sim.world.log.len();
    }
    println!("\n== Storyteller events fired ==");
    let mut counts: std::collections::BTreeMap<&str, u32> = Default::default();
    for (_, e) in &sim.world.story.fired {
        *counts.entry(e.as_str()).or_default() += 1;
    }
    for (e, n) in counts {
        println!("  {:<12} {n}", e);
    }
    println!("\n== Realm progress ==");
    for r in &sim.world.rivals {
        println!(
            "  {:<20} strength {:>5.1}, {} members, patron {}",
            r.name, r.strength, r.members, content.gods[&r.patron].name
        );
    }
    for (boss, (guild, day)) in &sim.world.realm_firsts {
        println!("  Realm first on {}: {guild} (day {day})", content.enemies[boss].name);
    }
    let active = sim.world.active_ids().len();
    let departed =
        sim.world.chars.values().filter(|c| matches!(c.status, gm_sim::character::LifeStatus::Departed { .. })).count();
    println!("\n  Guild: {active} members, {departed} departed, {} gold.", sim.world.gold);
}
