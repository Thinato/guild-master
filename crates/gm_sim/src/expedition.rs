//! Expeditions: travel to a dungeon or raid, fight its encounters in order, gather resources
//! between fights, and bring back loot, materials, injuries and sometimes bodies.
//!
//! Steppable: `advance` moves one combat tick (or one phase transition), so a presentation
//! layer can watch, pause and give orders. Headless code calls `run_to_end`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::character::CharId;
use crate::combat::{self, Battle, BattleReport, Outcome, Plan};
use crate::content::{Activity, ContentDb, DungeonKind};
use crate::professions::{self, Attempt};
use crate::world::{LogCategory, World};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpeditionSpec {
    pub dungeon: String,
    pub party: Vec<CharId>,
    pub plan: Plan,
    /// Who gathers which resource (node id -> gatherer).
    pub gatherers: BTreeMap<String, CharId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Fighting,
    /// Between encounters (gathering happened); `advance` starts the next fight.
    Between,
    Done,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Expedition {
    pub spec: ExpeditionSpec,
    pub encounter: usize,
    pub battle: Option<Battle>,
    pub phase: Phase,
    pub haul: BTreeMap<String, u32>,
    pub log: Vec<String>,
    pub outcome: Option<Outcome>,
    pub reports: Vec<BattleReport>,
    /// Packed consumables still carried.
    pub supplies: BTreeMap<String, u32>,
}

fn place_name(content: &ContentDb, dungeon: &str) -> String {
    format!("the {}", content.dungeons[dungeon].name.trim_start_matches("The ").trim_start_matches("the "))
}

/// Day the weekly reset happens (raid lockouts, destroyed rare nodes).
pub fn next_weekly_reset(world: &World, content: &ContentDb) -> i64 {
    let w = content.balance.calendar.raid_week_days as i64;
    (world.day() / w + 1) * w
}

/// Check a proposed expedition without changing anything.
pub fn validate(world: &World, content: &ContentDb, spec: &ExpeditionSpec) -> Result<(), String> {
    let d = content.dungeons.get(&spec.dungeon).ok_or_else(|| format!("unknown destination {}", spec.dungeon))?;
    if world.expedition.is_some() {
        return Err("an expedition is already underway".into());
    }
    let (lo, hi) = d.party;
    if spec.party.len() < lo || spec.party.len() > hi {
        return Err(format!("{} needs a party of {lo}-{hi}", d.name));
    }
    for &c in &spec.party {
        let ch = world.chars.get(c).ok_or("unknown party member")?;
        if !ch.is_active() {
            return Err(format!("{} cannot go", ch.name));
        }
        if crate::injury::is_laid_up(world, content, c) {
            return Err(format!("{} is laid up in the infirmary", ch.name));
        }
        if ch.activity == Activity::Sulking {
            return Err(format!("{} is sulking and refuses to come", ch.name));
        }
    }
    if d.kind == DungeonKind::Raid && world.lockouts.get(&d.id).is_some_and(|&day| day > world.day()) {
        return Err(format!("{} is locked until the weekly reset", d.name));
    }
    Ok(())
}

impl Expedition {
    pub fn start(world: &mut World, content: &ContentDb, spec: ExpeditionSpec) -> Result<Expedition, String> {
        validate(world, content, &spec)?;
        for &c in &spec.party {
            world.chars[c].activity = Activity::Expedition;
        }
        crate::relations::apply_party_thoughts(world, content, &spec.party);
        let (supplies, packed) = crate::hall::pack(world, content, &spec.party);
        let d = &content.dungeons[&spec.dungeon];
        let names: Vec<String> = spec.party.iter().map(|&c| world.chars[c].name.clone()).collect();
        let text = format!("An expedition sets out for {}: {}.", d.name, names.join(", "));
        world.log(LogCategory::Combat, false, spec.party.clone(), text.clone());
        let mut e = Expedition {
            spec,
            encounter: 0,
            battle: None,
            phase: Phase::Fighting,
            haul: BTreeMap::new(),
            log: vec![text],
            outcome: None,
            reports: Vec::new(),
            supplies,
        };
        if !packed.is_empty() {
            e.log.push(format!("Packed: {packed}."));
        }
        e.begin_fight(world, content);
        Ok(e)
    }

    fn alive_party(&self, world: &World) -> Vec<CharId> {
        self.spec.party.iter().copied().filter(|&c| world.chars[c].is_active()).collect()
    }

    fn begin_fight(&mut self, world: &mut World, content: &ContentDb) {
        let d = &content.dungeons[&self.spec.dungeon];
        let enc = &d.encounters[self.encounter];
        let party = self.alive_party(world);
        self.battle = Some(Battle::new(world, content, &enc.name, &party, &enc.enemies, &self.spec.plan));
        self.phase = Phase::Fighting;
    }

    /// One combat tick, or one phase transition.
    pub fn advance(&mut self, world: &mut World, content: &ContentDb) {
        match self.phase {
            Phase::Done => {}
            Phase::Between => self.begin_fight(world, content),
            Phase::Fighting => {
                let b = self.battle.as_mut().expect("fighting has a battle");
                b.step();
                if b.outcome.is_some() {
                    self.end_fight(world, content);
                }
            }
        }
    }

    fn end_fight(&mut self, world: &mut World, content: &ContentDb) {
        let place = place_name(content, &self.spec.dungeon);
        let bandages = crate::hall::supply_count(content, &self.supplies, crate::content::SupplyKind::Bandage);
        let battle = self.battle.as_mut().expect("battle");
        battle.field_care = bandages;
        let battle = &*battle;
        let rep = combat::resolve(world, content, battle, &place);
        crate::hall::take_supply(content, &mut self.supplies, crate::content::SupplyKind::Bandage, rep.bandages_used);
        if rep.bandages_used > 0 {
            self.log.push(format!("Bandaged {} of the fallen in the field.", rep.bandages_used));
        }
        let outcome = battle.outcome;
        self.log.extend(rep.lines.iter().cloned());
        self.reports.push(rep);
        let d = &content.dungeons[&self.spec.dungeon];
        if outcome != Some(Outcome::Victory) || self.alive_party(world).is_empty() {
            return self.finish(world, content, outcome.unwrap_or(Outcome::Retreat));
        }
        self.gather_after(world, content, self.encounter);
        if self.encounter + 1 >= d.encounters.len() {
            return self.finish(world, content, Outcome::Victory);
        }
        let alive = self.alive_party(world);
        let kits = crate::hall::use_repair_kits(world, content, &alive, &mut self.supplies);
        if kits > 0 {
            self.log.push(format!("Used {kits} repair kit(s) between fights."));
        }
        self.encounter += 1;
        self.phase = Phase::Between;
    }

    /// Assigned gatherers try the nodes reachable after this encounter.
    fn gather_after(&mut self, world: &mut World, content: &ContentDb, encounter: usize) {
        let d = content.dungeons[&self.spec.dungeon].clone();
        let today = world.day();
        let alive = self.alive_party(world);
        for (idx, (node, after)) in d.nodes.iter().enumerate() {
            if *after != encounter {
                continue;
            }
            let key = (d.id.clone(), idx);
            let ndef = &content.nodes[node];
            if world.destroyed_nodes.get(&key).is_some_and(|&until| until > today) {
                self.log.push(format!("The {} lies in ruins until the weekly reset.", ndef.name.to_lowercase()));
                continue;
            }
            let Some(&g) = self.spec.gatherers.get(node).filter(|g| alive.contains(g)) else { continue };
            let gname = world.chars[g].name.clone();
            let out = professions::gather(world, content, g, node);
            let line = match out.result {
                Attempt::Success => {
                    let got: Vec<String> = out
                        .yields
                        .iter()
                        .map(|(m, n)| {
                            *self.haul.entry(m.clone()).or_default() += n;
                            format!("{n} {}", content.materials[m].name.to_lowercase())
                        })
                        .collect();
                    format!("{gname} works the {} and gets {}.", ndef.name.to_lowercase(), got.join(" and "))
                }
                Attempt::Failure => format!("{gname} works the {} but gets nothing usable.", ndef.name.to_lowercase()),
                Attempt::CritFail => {
                    let reset = next_weekly_reset(world, content);
                    world.destroyed_nodes.insert(key, reset);
                    let text = format!(
                        "{gname} botched the {} and destroyed it. It won't be back until the weekly reset.",
                        ndef.name.to_lowercase()
                    );
                    world.log(LogCategory::Craft, true, vec![g], text.clone());
                    text
                }
            };
            self.log.push(line);
            // Gathering leaves you exposed.
            if world.rng.chance(content.balance.professions.gather_injury_chance) {
                crate::injury::injure(
                    world,
                    content,
                    g,
                    "deep_cut",
                    &format!("ambushed while gathering in {}", d.name),
                );
                self.log.push(format!("{gname} was ambushed while gathering."));
            }
        }
    }

    fn finish(&mut self, world: &mut World, content: &ContentDb, outcome: Outcome) {
        self.phase = Phase::Done;
        self.outcome = Some(outcome);
        let d = &content.dungeons[&self.spec.dungeon];
        for (m, n) in self.haul.iter().chain(&self.supplies) {
            *world.stockpile.entry(m.clone()).or_default() += n;
        }
        for &c in &self.spec.party {
            if world.chars[c].activity == Activity::Expedition {
                world.chars[c].activity = Activity::Leisure;
            }
        }
        let boss_down = self.reports.iter().any(|r| r.boss_killed.is_some());
        if d.kind == DungeonKind::Raid && boss_down {
            let reset = next_weekly_reset(world, content);
            world.lockouts.insert(d.id.clone(), reset);
        }
        let haul: Vec<String> =
            self.haul.iter().map(|(m, n)| format!("{n} {}", content.materials[m].name.to_lowercase())).collect();
        let verdict = match outcome {
            Outcome::Victory => "returns victorious",
            Outcome::Wipe => "was wiped out",
            Outcome::Retreat => "retreats",
        };
        let mut text = format!("The expedition to {} {verdict}.", d.name);
        if !haul.is_empty() {
            text.push_str(&format!(" Haul: {}.", haul.join(", ")));
        }
        self.log.push(text.clone());
        world.log(LogCategory::Combat, true, self.spec.party.clone(), text);
    }

    pub fn run_to_end(&mut self, world: &mut World, content: &ContentDb) {
        while self.phase != Phase::Done {
            self.advance(world, content);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{NewGame, Sim};
    use std::sync::Arc;

    #[test]
    fn dungeon_run_gathers_and_fights_in_order() {
        let content = Arc::new(ContentDb::builtin());
        let mut sim = Sim::new(content.clone(), &NewGame { seed: 4, level_range: (18, 20), ..Default::default() });
        for id in sim.world.active_ids() {
            if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
                let _ = crate::specs::set_spec(&mut sim.world, &content, id, &p, false);
            }
        }
        let miner = sim
            .world
            .active_ids()
            .into_iter()
            .max_by_key(|&c| professions::skill(&sim.world.chars[c], "mining").level)
            .unwrap();
        let mut party = vec![miner];
        party.extend(sim.world.active_ids().into_iter().filter(|&c| c != miner).take(4));
        let gatherers = ["copper_vein", "iron_vein", "emberite_vein"].iter().map(|n| (n.to_string(), miner)).collect();
        let spec = ExpeditionSpec { dungeon: "ember_mines".into(), party, plan: Plan::default(), gatherers };
        let mut e = Expedition::start(&mut sim.world, &content, spec).unwrap();
        e.run_to_end(&mut sim.world, &content);
        assert_eq!(e.phase, Phase::Done);
        assert!(!e.reports.is_empty());
        if e.outcome == Some(Outcome::Victory) {
            assert_eq!(e.reports.len(), 3);
            assert!(!e.haul.is_empty(), "a level-50+ miner should bring something home: {:?}", e.log);
        }
        assert!(sim.world.chars.values().all(|c| c.activity != Activity::Expedition));
    }
}
