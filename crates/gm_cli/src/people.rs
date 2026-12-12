//! M1 demo: people, needs, thoughts, specs, mood over 30 days.

use gm_sim::{Command, NewGame, Sim, mood};

use crate::Args;

pub fn mood_demo(args: &Args) {
    let days = if args.days == 0 { 30 } else { args.days };
    let mut sim = Sim::new(
        crate::content(args),
        &NewGame {
            seed: args.seed,
            ..Default::default()
        },
    );
    let content = sim.content.clone();
    println!(
        "== Guild Master: {days} days of guild life (seed {}) ==\n",
        args.seed
    );
    for (_, c) in &sim.world.chars {
        let class = &content.classes[&c.class];
        let traits: Vec<&str> = c
            .traits
            .iter()
            .map(|t| content.traits[t].name.as_str())
            .collect();
        println!(
            "  {:<22} lvl {:>2} {:<12} traits: {:<34} prefers: {}{}",
            c.full_name(),
            c.level,
            class.name,
            traits.join(", "),
            c.preferred_spec
                .as_deref()
                .and_then(|s| class.spec(s))
                .map(|s| s.name.as_str())
                .unwrap_or("-"),
            c.hated_spec
                .as_deref()
                .and_then(|s| class.spec(s))
                .map(|s| format!(", hates {}", s.name))
                .unwrap_or_default(),
        );
    }

    // The guild master assigns specs on day 1: alternate between honoring and ignoring wishes.
    let mut honor = true;
    for id in sim.world.active_ids() {
        let c = &sim.world.chars[id];
        if c.level < content.balance.specs.unlock_level {
            continue;
        }
        let class = &content.classes[&c.class];
        let pref = c.preferred_spec.clone().unwrap_or_default();
        let spec = if honor {
            pref
        } else {
            class
                .specs
                .iter()
                .find(|s| s.id != pref)
                .unwrap()
                .id
                .clone()
        };
        honor = !honor;
        sim.apply(Command::SetSpec {
            who: id.to_u64(),
            spec,
        })
        .expect("spec");
    }
    sim.world.auto_spec = true;

    let mut seen = 0;
    for day in 1..=days {
        sim.run_days(1);
        for e in &sim.world.log[seen..] {
            println!(
                "  [{}] {}{}",
                gm_sim::calendar::format(&content.balance.calendar, e.tick),
                if e.letter { "✉ " } else { "" },
                e.text
            );
        }
        seen = sim.world.log.len();
        if day == 1 || day % 10 == 0 || args.verbose {
            println!("\n-- Day {day}: {} --", sim.date_string());
            for (_, c) in &sim.world.chars {
                let thoughts: Vec<String> = c
                    .thoughts
                    .iter()
                    .map(|t| {
                        format!(
                            "{} {:+.0}",
                            mood::thought_label(&sim.world, &content, t),
                            gm_sim::Character::thought_mood(t, content.thought(&t.id).stack_mult)
                        )
                    })
                    .collect();
                println!(
                    "  {:<22} mood {:>5.1}  {}",
                    c.full_name(),
                    c.mood,
                    thoughts.join("; ")
                );
            }
            println!();
        }
    }
}
