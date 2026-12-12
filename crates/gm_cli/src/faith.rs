//! M3 demo: pantheon, favor, blessings, wrath and Divine Tides over a year.

use gm_sim::world::LogCategory;
use gm_sim::{NewGame, Sim, calendar, faith};

use crate::Args;

pub fn faith_demo(args: &Args) {
    let days = if args.days == 0 { 84 } else { args.days };
    let mut sim = Sim::new(crate::content(args), &NewGame { seed: args.seed, ..Default::default() });
    sim.world.auto_spec = true;
    let content = sim.content.clone();
    println!("== The pantheon ==");
    for g in content.gods.values() {
        let n = sim.world.chars.values().filter(|c| c.god.as_deref() == Some(&g.id)).count();
        println!("  {:<8} {:<22} domains {:?}, {n} followers in the guild", g.name, g.title, g.domains);
    }
    println!("\n== {days} days of faith (seed {}) ==", args.seed);
    let mut seen = 0;
    for _ in 0..days {
        sim.run_days(1);
        for e in sim.world.log[seen..].iter().filter(|e| e.category == LogCategory::Faith) {
            println!("[{}] {}", calendar::format(&content.balance.calendar, e.tick), e.text);
        }
        seen = sim.world.log.len();
    }
    println!("\n== Favor at the end ==");
    for c in sim.world.chars.values().filter(|c| c.is_active()) {
        let god = c.god.as_deref().map(|g| content.gods[g].name.as_str()).unwrap_or("(faithless)");
        let effects: Vec<&str> = c.effects.iter().map(|e| content.effects[&e.id].name.as_str()).collect();
        let favor = if c.god.is_some() { format!("{:>6.1}", c.favor) } else { "     -".into() };
        println!("  {:<22} {:<12} favor {favor}  {}", c.full_name(), god, effects.join(", "));
    }
    println!("\n== Worship ==");
    for (g, w) in faith::worship(&sim.world, &content) {
        println!("  {:<8} {w:.0}", content.gods[&g].name);
    }
}
