//! M5 demo: the four loot policies, their drama, and an heirloom changing hands.

use gm_sim::combat::{self, Battle, Plan};
use gm_sim::loot::LootPolicy;
use gm_sim::world::LogCategory;
use gm_sim::{NewGame, Sim, items, mood, specs};

use crate::Args;

fn guild(args: &Args) -> Sim {
    let mut sim =
        Sim::new(crate::content(args), &NewGame { seed: args.seed, level_range: (17, 20), ..Default::default() });
    sim.world.auto_loot = true;
    let content = sim.content.clone();
    for id in sim.world.active_ids() {
        if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
            let _ = specs::set_spec(&mut sim.world, &content, id, &p, false);
        }
    }
    sim
}

pub fn loot_demo(args: &Args) {
    for policy in [LootPolicy::MasterLooter, LootPolicy::NeedGreed, LootPolicy::LootCouncil, LootPolicy::Dkp] {
        let mut sim = guild(args);
        let content = sim.content.clone();
        sim.world.loot_policy = policy;
        println!("\n=== Loot policy: {policy:?} — four runs on Forgemaster Ulgrin ===");
        let mut seen = sim.world.log.len();
        for run in 1..=4 {
            let party = crate::combat::pick_party(&sim, 5);
            let mut b = Battle::new(
                &mut sim.world,
                &content,
                "The Great Forge",
                &party,
                &["forgemaster_ulgrin".into()],
                &Plan::default(),
            );
            b.run();
            combat::resolve(&mut sim.world, &content, &b, "the Ember Mines");
            for e in
                sim.world.log[seen..].iter().filter(|e| matches!(e.category, LogCategory::Loot | LogCategory::Death))
            {
                println!("  run {run}: {}{}", if e.letter { "✉ " } else { "" }, e.text);
            }
            seen = sim.world.log.len();
            sim.run_days(2);
            seen = seen.max(sim.world.log.len());
        }
        println!("  -- loot feelings --");
        for (_, c) in sim.world.chars.iter().filter(|(_, c)| c.is_active()) {
            let t: Vec<String> = c
                .thoughts
                .iter()
                .filter(|t| {
                    matches!(
                        t.id.as_str(),
                        "got_drop"
                            | "passed_over"
                            | "lost_roll"
                            | "rival_got_drop"
                            | "council_rigged"
                            | "favoritism"
                            | "locked_out"
                    )
                })
                .map(|t| {
                    format!(
                        "{} {:+.0}",
                        mood::thought_label(&sim.world, &content, t),
                        gm_sim::Character::thought_mood(t, content.thought(&t.id).stack_mult)
                    )
                })
                .collect();
            if !t.is_empty() {
                println!("  {:<22} {}", c.full_name(), t.join("; "));
            }
        }
    }

    println!("\n=== An heirloom ===");
    let mut sim = guild(args);
    let content = sim.content.clone();
    let (parent, other) = (sim.world.active_ids()[0], sim.world.active_ids()[1]);
    let child = gm_sim::life::spawn_child(&mut sim.world, &content, parent, other);
    sim.world.chars[child].status = gm_sim::character::LifeStatus::Active;
    let sword = items::create(
        &mut sim.world,
        &content,
        "ashmaw_fang",
        gm_sim::content::Quality::Masterwork,
        "Dropped by Ashmaw, the Furnace Wyrm in the Furnace Lair.".into(),
    );
    items::add_history(&mut sim.world, &content, sword, "Slew 14 cinder imps.".into());
    sim.world.chars[parent].class = "warrior".into();
    items::equip(&mut sim.world, &content, parent, sword);
    gm_sim::life::kill(&mut sim.world, &content, parent, "a rockslide", None, None);
    let seen = sim.world.log.len().saturating_sub(3);
    for e in &sim.world.log[seen..] {
        println!("  {}", e.text);
    }
    println!("  History of {}:", items::display_name(&content, &sim.world.items[sword]));
    for h in &sim.world.items[sword].history {
        println!("    - {h}");
    }
}
