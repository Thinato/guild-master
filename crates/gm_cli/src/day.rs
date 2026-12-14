//! A day at the hall, minute by minute: every time someone starts doing something new, a line.

use std::collections::BTreeMap;

use gm_sim::content::Need;
use gm_sim::{NewGame, Sim, agents};

use crate::Args;

pub fn day_demo(args: &Args) {
    let mut sim = Sim::new(crate::content(args), &NewGame { seed: args.seed, ..Default::default() });
    sim.run_days(args.days);
    println!("== A day at the hall (seed {}, after {} days) ==\n", args.seed, args.days);
    let mut last: BTreeMap<_, String> = BTreeMap::new();
    for _ in 0..24 * 60 {
        sim.step_minute();
        let w = &sim.world;
        for &id in w.agents.keys() {
            if !w.chars[id].is_active() && !args.verbose {
                continue;
            }
            let text = agents::describe(w, id).unwrap_or_default();
            if last.get(&id) != Some(&text) {
                let c = &w.chars[id];
                println!(
                    "{:02}:{:02}  {:<10} {:<58} food {:.2} rest {:.2} mood {:>3.0}",
                    w.tick % 24,
                    w.minute,
                    c.name,
                    text,
                    c.need(Need::Food),
                    c.need(Need::Rest),
                    c.mood
                );
                last.insert(id, text);
            }
        }
    }
}
