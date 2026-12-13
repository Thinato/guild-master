//! M6 demo: a dungeon run with a miner gathering ore, then crafting gear from the haul.

use gm_sim::combat::Plan;
use gm_sim::expedition::ExpeditionSpec;
use gm_sim::professions::{self, OrderTarget, WorkOrder};
use gm_sim::world::LogCategory;
use gm_sim::{CharId, NewGame, Sim, items, specs};

use crate::Args;

fn best_at(sim: &Sim, prof: &str) -> CharId {
    sim.world.active_ids().into_iter().max_by_key(|&c| professions::skill(&sim.world.chars[c], prof).level).unwrap()
}

pub fn crafting_demo(args: &Args) {
    let mut sim =
        Sim::new(crate::content(args), &NewGame { seed: args.seed, level_range: (17, 20), ..Default::default() });
    sim.world.auto_loot = true;
    let content = sim.content.clone();
    for id in sim.world.active_ids() {
        if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
            let _ = specs::set_spec(&mut sim.world, &content, id, &p, false);
        }
    }
    let miner = best_at(&sim, "mining");
    let smith = best_at(&sim, "blacksmithing");
    let skill = |sim: &Sim, c: CharId, p: &str| professions::skill(&sim.world.chars[c], p);
    println!("== Guild specialists ==");
    println!(
        "  Miner: {} (mining {}, {:?})",
        sim.world.chars[miner].full_name(),
        skill(&sim, miner, "mining").level,
        skill(&sim, miner, "mining").passion
    );
    println!(
        "  Smith: {} (blacksmithing {}, {:?})",
        sim.world.chars[smith].full_name(),
        skill(&sim, smith, "blacksmithing").level,
        skill(&sim, smith, "blacksmithing").passion
    );

    for run in 1..=3 {
        let mut party = crate::combat::pick_party(&sim, 4);
        party.retain(|&c| c != miner);
        party.truncate(4);
        party.insert(0, miner);
        let gatherers = content.nodes.keys().map(|n| (n.clone(), miner)).collect();
        let spec =
            ExpeditionSpec { dungeon: "ember_mines".into(), party, plan: Plan::default(), gatherers, leader: None };
        println!("\n== Run {run} to the Ember Mines ({}) ==", sim.date_string());
        match sim.run_expedition(spec) {
            Ok(e) => e.log.iter().for_each(|l| println!("  {l}")),
            Err(err) => println!("  could not go: {err}"),
        }
        sim.run_days(7); // wait out the weekly reset so destroyed veins regrow
    }
    println!("\n== Stockpile ==");
    for (m, n) in &sim.world.stockpile {
        println!("  {:<14} {n}", content.materials[m].name);
    }

    println!("\n== Work orders at the forge ==");
    for (recipe, n) in
        [("craft_emberite_plate", 2), ("craft_emberite_helm", 1), ("craft_iron_cuirass", 1), ("craft_repair_kit", 3)]
    {
        println!("  {} x{n}", content.recipes[recipe].name);
        sim.world.work_orders.push(WorkOrder { recipe: recipe.into(), target: OrderTarget::Count(n), done: 0 });
    }
    let seen = sim.world.log.len();
    let before = skill(&sim, smith, "blacksmithing").level;
    sim.run_days(6);
    for e in sim.world.log[seen..].iter().filter(|e| e.category == LogCategory::Craft) {
        println!("  {}{}", if e.letter { "✉ " } else { "" }, e.text);
    }
    println!(
        "  {} went from blacksmithing {before} to {}.",
        sim.world.chars[smith].name,
        skill(&sim, smith, "blacksmithing").level
    );
    for (id, it) in sim.world.items.iter().filter(|(_, i)| i.maker.is_some()) {
        let _ = id;
        println!("\n  {}:", items::display_name(&content, it));
        for h in &it.history {
            println!("    - {h}");
        }
    }
}
