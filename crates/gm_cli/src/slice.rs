//! The vertical slice, played headless by a simple automated guild master: dungeon runs for
//! Emberite, forging fire-resistant plate, gearing up, then raiding Ashmaw. Prints the story.

use gm_sim::combat::Plan;
use gm_sim::content::{AbilityKind, DungeonKind};
use gm_sim::expedition::ExpeditionSpec;
use gm_sim::professions::{self, OrderTarget};
use gm_sim::world::LogCategory;
use gm_sim::{CharId, Command, NewGame, Sim, calendar, items};

use crate::Args;

fn plan_for(sim: &Sim, party: &[CharId]) -> Plan {
    let interrupter = party.iter().copied().find(|&id| {
        let c = &sim.world.chars[id];
        sim.content
            .abilities
            .values()
            .any(|a| a.class == c.class && a.kind == AbilityKind::Interrupt && c.level >= a.unlock)
    });
    Plan { interrupter, cooldowns_at: Some(0.6) }
}

fn available(sim: &Sim) -> Vec<CharId> {
    sim.world
        .active_ids()
        .into_iter()
        .filter(|&c| !gm_sim::injury::is_laid_up(&sim.world, &sim.content, c))
        .filter(|&c| sim.world.chars[c].activity != gm_sim::content::Activity::Sulking)
        .collect()
}

pub fn slice_demo(args: &Args) {
    let trips = if args.days == 0 { 40 } else { args.days.div_ceil(3) };
    let mut sim = Sim::new(crate::content(args), &NewGame { seed: args.seed, ..Default::default() });
    sim.world.auto_loot = true;
    sim.world.auto_spec = true;
    let content = sim.content.clone();
    for id in sim.world.active_ids() {
        if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
            let _ = sim.apply(Command::SetSpec { who: id.to_u64(), spec: p });
        }
    }
    let gods: std::collections::BTreeSet<String> = sim.world.chars.values().filter_map(|c| c.god.clone()).collect();
    println!(
        "== Vertical slice (seed {}) — {} members, {} gods worshipped, storyteller {} ==",
        args.seed,
        sim.world.active_ids().len(),
        gods.len(),
        content.storytellers[&sim.world.story.storyteller].name
    );
    let siblings: Vec<String> = sim
        .world
        .active_ids()
        .into_iter()
        .flat_map(|a| {
            gm_sim::relations::kin(&sim.world, a)
                .into_iter()
                .filter(|(_, k)| *k == gm_sim::content::RelKind::Sibling)
                .map(move |(b, _)| (a, b))
        })
        .filter(|(a, b)| a < b)
        .map(|(a, b)| format!("{} & {}", sim.world.chars[a].full_name(), sim.world.chars[b].name))
        .collect();
    println!("Siblings in the guild: {}", siblings.join("; "));
    // Standing work orders: keep forging fire gear while there is Emberite.
    for (recipe, n) in
        [("craft_emberite_plate", 3), ("craft_emberite_helm", 3), ("craft_emberite_charm", 4), ("craft_repair_kit", 2)]
    {
        let _ = sim.apply(Command::AddWorkOrder { recipe: recipe.into(), target: OrderTarget::UntilStock(n) });
    }
    let mut seen = sim.world.log.len();
    for trip in 1..=trips {
        let mut levels: Vec<u32> = available(&sim).iter().map(|&c| sim.world.chars[c].level).collect();
        levels.sort_unstable_by(|a, b| b.cmp(a));
        levels.truncate(10);
        let avg = levels.iter().sum::<u32>() / levels.len().max(1) as u32;
        let raid_ready = avg >= 20
            && levels.len() >= 8
            && sim.world.lockouts.get("furnace_lair").is_none_or(|&d| d <= sim.world.day());
        let dungeon = if raid_ready { "furnace_lair" } else { "ember_mines" };
        let d = &content.dungeons[dungeon];
        let size = d.party.1;
        let mut party = crate::combat::pick_party(&sim, size);
        party.retain(|c| available(&sim).contains(c));
        let miner =
            available(&sim).into_iter().max_by_key(|&c| professions::skill(&sim.world.chars[c], "mining").level);
        if d.kind == DungeonKind::Dungeon
            && let Some(m) = miner
            && !party.contains(&m)
        {
            party.pop();
            party.insert(0, m);
        }
        let gatherers = d.node_slots().into_iter().filter_map(|(_, n)| miner.map(|m| (n, m))).collect();
        let spec =
            ExpeditionSpec { dungeon: dungeon.into(), plan: plan_for(&sim, &party), party, gatherers, leader: None };
        println!("\n--- Trip {trip} ({}): {} (top-10 avg level {avg}) ---", sim.date_string(), d.name);
        match sim.run_expedition(spec) {
            Ok(e) => {
                for l in e.log.iter().filter(|l| !l.contains(" works the ")) {
                    println!("  {l}");
                }
            }
            Err(err) => println!("  stayed home: {err}"),
        }
        sim.run_days(2);
        items::auto_equip_vault(&mut sim.world, &content);
        for e in &sim.world.log[seen..] {
            let notable = e.letter
                && matches!(
                    e.category,
                    LogCategory::Death
                        | LogCategory::Family
                        | LogCategory::Craft
                        | LogCategory::Story
                        | LogCategory::Mood
                )
                || (e.category == LogCategory::Craft && e.text.contains("crafted"))
                || e.text.contains("now uses");
            if notable && !e.text.contains("The expedition to") {
                println!(
                    "  [{}] {}",
                    calendar::format(&content.balance.calendar, e.tick),
                    e.text.lines().next().unwrap_or_default()
                );
            }
        }
        seen = sim.world.log.len();
    }
    println!("\n== Grief in the guild ==");
    let mut any = false;
    for (id, c) in sim.world.chars.iter().filter(|(_, c)| c.is_alive()) {
        for t in c.thoughts.iter().filter(|t| t.id.ends_with("_died") && t.id != "guildmate_died") {
            println!("  {} — {} ({:+.0})", c.full_name(), gm_sim::mood::thought_label(&sim.world, &content, t), t.mood);
            any = true;
        }
        if let Some(v) = &c.vendetta {
            println!(
                "  {} has sworn vengeance on {} for {}.",
                c.full_name(),
                content.enemies[&v.enemy].name,
                sim.world.name(v.victim)
            );
        }
        let _ = id;
    }
    if !any {
        println!("  Nobody close to the fallen is grieving right now (or nobody fell).");
    }
    let fallen: Vec<String> = sim
        .world
        .chars
        .values()
        .filter(|c| !c.is_alive() && matches!(c.status, gm_sim::character::LifeStatus::Dead { .. }))
        .map(|c| c.full_name())
        .collect();
    println!("  Memorial hall: {}", if fallen.is_empty() { "empty".into() } else { fallen.join(", ") });
    for (boss, (guild, day)) in &sim.world.realm_firsts {
        println!("  Realm first on {}: {guild} (day {day})", content.enemies[boss].name);
    }
}
