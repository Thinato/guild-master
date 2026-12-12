//! M4 demo: a text combat log — a party against a scripted boss, then the aftermath.

use gm_sim::combat::{self, Battle, Plan};
use gm_sim::content::Role;
use gm_sim::{CharId, NewGame, Sim, specs};

use crate::Args;

/// Build a sensible party: tanks, healers, then damage dealers.
pub fn pick_party(sim: &Sim, size: usize) -> Vec<CharId> {
    let role = |id: CharId| {
        let c = &sim.world.chars[id];
        c.spec.as_deref().and_then(|s| sim.content.classes[&c.class].spec(s)).map(|s| s.role).unwrap_or(Role::Damage)
    };
    let ids: Vec<CharId> = sim
        .world
        .active_ids()
        .into_iter()
        .filter(|&id| !gm_sim::injury::is_laid_up(&sim.world, &sim.content, id))
        .collect();
    let (tanks, healers) = if size >= 8 { (2, 2) } else { (1, 1) };
    let mut party: Vec<CharId> = ids.iter().copied().filter(|&i| role(i) == Role::Tank).take(tanks).collect();
    party.extend(ids.iter().copied().filter(|&i| role(i) == Role::Healer).take(healers));
    for &id in &ids {
        if party.len() >= size {
            break;
        }
        if !party.contains(&id) {
            party.push(id);
        }
    }
    party
}

pub fn print_battle(sim: &Sim, b: &Battle) {
    for e in &b.events {
        println!("  [{:>5.1}s] {}", e.t, e.text);
    }
    println!("  {:<10} {:<12} {:>7} {:>7} {:>8} {:>4}  state", "name", "role", "dmg", "heal", "mistakes", "int");
    for u in b.party() {
        let class = u.char_id.map(|c| sim.content.classes[&sim.world.chars[c].class].name.clone()).unwrap_or_default();
        println!(
            "  {:<10} {:<12} {:>7.0} {:>7.0} {:>8} {:>4}  {:?}",
            u.name,
            format!("{:?} {class}", u.role).chars().take(12).collect::<String>(),
            u.damage_done,
            u.healing_done,
            u.mistakes,
            u.interrupts,
            u.state
        );
    }
}

pub fn combat_demo(args: &Args) {
    let mut sim =
        Sim::new(crate::content(args), &NewGame { seed: args.seed, level_range: (16, 20), ..Default::default() });
    let content = sim.content.clone();
    for id in sim.world.active_ids() {
        if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
            let _ = specs::set_spec(&mut sim.world, &content, id, &p, false);
        }
    }
    for (enemy, size, place, room) in [
        ("forgemaster_ulgrin", 5, "the Ember Mines", "The Great Forge"),
        ("ashmaw", 10, "the Furnace Lair", "Ashmaw's roost"),
    ] {
        let party = pick_party(&sim, size);
        let interrupter = party.iter().copied().find(|&id| {
            let c = &sim.world.chars[id];
            content
                .abilities
                .values()
                .any(|a| a.class == c.class && a.kind == gm_sim::content::AbilityKind::Interrupt && c.level >= a.unlock)
        });
        let plan = Plan { interrupter, cooldowns_at: Some(0.6) };
        let names: Vec<String> = party.iter().map(|&p| sim.world.chars[p].name.clone()).collect();
        println!("\n=== {} vs {} ({}) ===", names.join(", "), content.enemies[enemy].name, place);
        if let Some(i) = interrupter {
            println!("  Plan: {} handles interrupts; cooldowns at 60% boss health.", sim.world.chars[i].name);
        }
        let mut b = Battle::new(&mut sim.world, &content, room, &party, &[enemy.to_string()], &plan);
        b.run();
        print_battle(&sim, &b);
        let seen = sim.world.log.len();
        let rep = combat::resolve(&mut sim.world, &content, &b, place);
        println!("  -- aftermath --");
        for e in &sim.world.log[seen..] {
            println!("  {}{}", if e.letter { "✉ " } else { "" }, e.text);
        }
        let _ = rep;
    }
}
