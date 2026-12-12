//! Tuning tool: win rate and fight length against each boss, by guild level and gear.

use gm_sim::combat::{Battle, Outcome, Plan};
use gm_sim::content::{AbilityKind, Quality};
use gm_sim::{NewGame, Sim, items, specs};

use crate::Args;

fn guild(args: &Args, seed: u64, level: u32, emberite: bool) -> Sim {
    let mut sim = Sim::new(crate::content(args), &NewGame { seed, level_range: (level, level), ..Default::default() });
    let content = sim.content.clone();
    for id in sim.world.active_ids() {
        if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
            let _ = specs::set_spec(&mut sim.world, &content, id, &p, false);
        }
        if emberite {
            for def in [
                "emberite_plate",
                "emberite_helm",
                "emberite_charm",
                "smouldering_wand",
                "imp_hide_vest",
                "cinderweave_robe",
            ] {
                let it = items::create(&mut sim.world, &content, def, Quality::Fine, "test".into());
                if items::upgrade_value(&sim.world, &content, id, it) > 0.0 {
                    items::equip(&mut sim.world, &content, id, it);
                }
            }
        }
    }
    sim
}

pub fn balance_demo(args: &Args) {
    let fights = [("forgemaster_ulgrin", 5), ("ashmaw", 10)];
    println!("{:<20} {:>5} {:>8} {:>6} {:>8} {:>8}", "boss", "level", "gear", "wins", "avg s", "downed");
    for (boss, size) in fights {
        for level in [10, 12, 14, 16, 18, 20, 22] {
            for gear in [false, true] {
                let (mut wins, mut time, mut downed) = (0, 0.0, 0);
                let n = 12;
                for seed in 0..n {
                    let mut sim = guild(args, 1000 + seed, level, gear);
                    let content = sim.content.clone();
                    let party = crate::combat::pick_party(&sim, size);
                    let interrupter = party.iter().copied().find(|&id| {
                        let c = &sim.world.chars[id];
                        content
                            .abilities
                            .values()
                            .any(|a| a.class == c.class && a.kind == AbilityKind::Interrupt && c.level >= a.unlock)
                    });
                    let plan = Plan { interrupter, cooldowns_at: Some(0.6) };
                    let mut b = Battle::new(&mut sim.world, &content, "test", &party, &[boss.to_string()], &plan);
                    b.run();
                    if b.outcome == Some(Outcome::Victory) {
                        wins += 1;
                    }
                    time += b.time;
                    downed += b.party().filter(|u| u.state != gm_sim::combat::UnitState::Fighting).count();
                }
                println!(
                    "{:<20} {:>5} {:>8} {:>3}/{n} {:>8.0} {:>8.1}",
                    boss,
                    level,
                    if gear { "geared" } else { "starter" },
                    wins,
                    time / n as f32,
                    downed as f32 / n as f32
                );
            }
        }
    }
}
