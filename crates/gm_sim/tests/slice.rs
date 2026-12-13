//! The vertical slice, headless: a 12-member guild gathers the dungeon's rare resource,
//! forges it into fire gear, and takes on the raid boss; deaths leave kin grieving.

use std::sync::Arc;

use gm_sim::combat::Plan;
use gm_sim::expedition::ExpeditionSpec;
use gm_sim::professions::{self, OrderTarget};
use gm_sim::{CharId, Command, ContentDb, NewGame, Sim};

fn party(sim: &Sim, size: usize, miner: Option<CharId>) -> Vec<CharId> {
    let mut ids: Vec<CharId> = sim
        .world
        .active_ids()
        .into_iter()
        .filter(|&c| {
            !gm_sim::injury::is_laid_up(&sim.world, &sim.content, c)
                && sim.world.chars[c].activity != gm_sim::content::Activity::Sulking
        })
        .collect();
    ids.sort_by_key(|&c| std::cmp::Reverse(sim.world.chars[c].level));
    if let Some(m) = miner.filter(|m| ids.contains(m)) {
        ids.retain(|&c| c != m);
        ids.insert(0, m);
    }
    ids.truncate(size);
    ids
}

#[test]
fn vertical_slice_loop_runs() {
    let content = Arc::new(ContentDb::builtin());
    let (mut emberite_gear, mut raids, mut sibling_grief, mut gathered) = (0, 0, 0, 0);
    for seed in 1..=3 {
        let mut sim = Sim::new(content.clone(), &NewGame { seed, ..Default::default() });
        sim.world.auto_loot = true;
        sim.world.auto_spec = true;
        assert_eq!(sim.world.active_ids().len(), 12);
        for id in sim.world.active_ids() {
            if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
                let _ = sim.apply(Command::SetSpec { who: id.to_u64(), spec: p });
            }
        }
        sim.apply(Command::AddWorkOrder { recipe: "craft_emberite_helm".into(), target: OrderTarget::Count(6) })
            .unwrap();
        let miner =
            sim.world.active_ids().into_iter().max_by_key(|&c| professions::skill(&sim.world.chars[c], "mining").level);
        for trip in 0..30 {
            let raid = trip % 3 == 2 && sim.world.active_ids().len() >= 8;
            let (dungeon, size) = if raid { ("furnace_lair", 10) } else { ("ember_mines", 5) };
            let p = party(&sim, size, if raid { None } else { miner });
            let gatherers = content.nodes.keys().filter_map(|n| miner.map(|m| (n.clone(), m))).collect();
            let spec =
                ExpeditionSpec { dungeon: dungeon.into(), party: p, plan: Plan::default(), gatherers, leader: None };
            if let Ok(e) = sim.run_expedition(spec) {
                raids += raid as u32;
                gathered += e.haul.get("emberite_ore").copied().unwrap_or(0);
            }
            sim.run_days(2);
            gm_sim::items::auto_equip_vault(&mut sim.world, &content);
        }
        emberite_gear +=
            sim.world.items.values().filter(|i| i.def.starts_with("emberite_") && i.maker.is_some()).count();
        sibling_grief += sim.world.chars.values().filter(|c| c.thoughts.iter().any(|t| t.id == "sibling_died")).count()
            + sim.world.log.iter().filter(|e| e.text.contains("(sibling)")).count();
    }
    assert!(gathered > 0, "the rare resource was never gathered");
    assert!(emberite_gear > 0, "no fire gear was forged from it");
    assert!(raids > 0, "the raid boss was never attempted");
    assert!(sibling_grief > 0, "no death left a sibling grieving across three guilds");
}
