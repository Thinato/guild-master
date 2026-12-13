//! M10 demo: the hall as a supply chain — rooms, stations, upgrades, spoilage, wages, and
//! supplies packed for an expedition.

use gm_sim::combat::Plan;
use gm_sim::expedition::ExpeditionSpec;
use gm_sim::professions::OrderTarget;
use gm_sim::world::LogCategory;
use gm_sim::{Command, NewGame, Sim, calendar};

use crate::Args;

fn rooms(sim: &Sim) {
    for r in &sim.world.rooms {
        let d = r.def(&sim.content);
        let t = r.tier_def(&sim.content);
        println!("  #{:<2} {:<18} {:<16} at ({:>2},{:>2}) {}x{}", r.id, d.name, t.name, r.x, r.y, d.size.0, d.size.1);
    }
}

fn apply(sim: &mut Sim, cmd: Command) {
    let label = format!("{cmd:?}");
    match sim.apply(cmd) {
        Ok(()) => println!("  ok: {label}"),
        Err(e) => println!("  refused: {label}: {e}"),
    }
}

pub fn hall_demo(args: &Args) {
    let mut sim = Sim::new(crate::content(args), &NewGame { seed: args.seed, ..Default::default() });
    sim.world.auto_loot = true;
    let content = sim.content.clone();
    println!("== The hall on day one ==");
    rooms(&sim);
    println!("  stockpile: {:?}", sim.world.stockpile);

    println!("\n== Building an alchemy lab (flasks need a station) ==");
    apply(&mut sim, Command::BuildRoom { kind: "alchemy_lab".into(), x: 2, y: 2 });
    apply(&mut sim, Command::BuildRoom { kind: "alchemy_lab".into(), x: 36, y: 21 });
    let alchemist = sim
        .world
        .active_ids()
        .into_iter()
        .max_by_key(|&c| gm_sim::professions::skill(&sim.world.chars[c], "alchemy").level)
        .unwrap();
    let lvl = gm_sim::professions::skill(&sim.world.chars[alchemist], "alchemy").level;
    println!("  {} (alchemy {lvl}) is told to brew.", sim.world.chars[alchemist].full_name());
    apply(&mut sim, Command::SetWorkPriority { who: alchemist.to_u64(), profession: "alchemy".into(), priority: 1 });
    sim.world.chars[alchemist].professions.entry("alchemy".into()).or_default().level = lvl.max(30);
    for (r, n) in [("brew_fire_ward", 10), ("cook_hearty_stew", 12), ("sew_bandages", 10)] {
        apply(&mut sim, Command::AddWorkOrder { recipe: r.into(), target: OrderTarget::UntilStock(n) });
    }

    println!("\n== A dungeon run brings herbs home ==");
    let miner = sim
        .world
        .active_ids()
        .into_iter()
        .max_by_key(|&c| gm_sim::professions::skill(&sim.world.chars[c], "mining").level)
        .unwrap();
    let herbalist = sim
        .world
        .active_ids()
        .into_iter()
        .max_by_key(|&c| gm_sim::professions::skill(&sim.world.chars[c], "herbalism").level)
        .unwrap();
    let mut party = crate::combat::pick_party(&sim, 5);
    for g in [miner, herbalist] {
        if !party.contains(&g) {
            party.pop();
            party.insert(0, g);
        }
    }
    let gatherers = content
        .nodes
        .values()
        .map(|n| (n.id.clone(), if n.profession == "herbalism" { herbalist } else { miner }))
        .collect();
    let spec = ExpeditionSpec { dungeon: "ember_mines".into(), party, plan: Plan::default(), gatherers, leader: None };
    if let Ok(e) = sim.run_expedition(spec) {
        for l in &e.log {
            println!("  {l}");
        }
    }
    println!("\n== Two weeks at home: crafting, spoilage, wages, alerts ==");
    let seen = sim.world.log.len();
    sim.run_days(14);
    for e in sim.world.log[seen..].iter().filter(|e| matches!(e.category, LogCategory::Economy | LogCategory::Craft)) {
        println!("  [{}] {}", calendar::format(&content.balance.calendar, e.tick), e.text);
    }
    println!("  stockpile: {:?}", sim.world.stockpile);

    println!("\n== Upgrades ==");
    sim.world.gold += 2000;
    let barracks = sim.world.rooms.iter().find(|r| r.kind == "barracks").unwrap().id;
    apply(&mut sim, Command::UpgradeRoom { room: barracks });
    apply(&mut sim, Command::UpgradeRoom { room: barracks });
    sim.run_days(2);
    let c = sim.world.active_ids()[0];
    let t: Vec<String> =
        sim.world.chars[c].thoughts.iter().map(|t| gm_sim::mood::thought_label(&sim.world, &content, t)).collect();
    println!("  {} now thinks: {}", sim.world.chars[c].name, t.join("; "));
    rooms(&sim);

    println!("\n== Next run: supplies get packed ==");
    let party = crate::combat::pick_party(&sim, 5);
    let spec = ExpeditionSpec {
        dungeon: "ember_mines".into(),
        party: party.clone(),
        plan: Plan::default(),
        gatherers: Default::default(),
        leader: None,
    };
    if let Ok(e) = sim.run_expedition(spec) {
        for l in e.log.iter().take(3) {
            println!("  {l}");
        }
    }
}
