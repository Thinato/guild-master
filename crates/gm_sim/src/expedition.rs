//! Expeditions: the party walks a dungeon map room by room. Rooms on the route to the goal
//! must be cleared (or sneaked past, if the enemies are avoidable); side rooms are detours
//! the party leader weighs: loot (gold caches, nodes someone can gather) against the harm a
//! fight would do, judged from a mock fight and the leader's temperament (greedy, cautious,
//! reckless). They fight, gather, open caches, and bring back loot, materials, injuries and
//! sometimes bodies.
//!
//! Steppable: `advance` moves one combat tick (a fight step, a few steps of walking, a beat
//! of gathering), so a presentation layer can watch, pause and give orders. Headless code
//! calls `run_to_end`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::character::CharId;
use crate::combat::{self, Battle, BattleReport, Outcome, Plan, Side, UnitState};
use crate::content::{Activity, ContentDb, DungeonDef, DungeonKind, TraitFlag};
use crate::professions::{self, Attempt};
use crate::world::{LogCategory, World};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpeditionSpec {
    pub dungeon: String,
    pub party: Vec<CharId>,
    pub plan: Plan,
    /// Who gathers which resource (node id -> gatherer).
    pub gatherers: BTreeMap<String, CharId>,
    /// Who makes the calls on the way (default: the highest level).
    #[serde(default)]
    pub leader: Option<CharId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Walking a passage toward `target`.
    Walking,
    /// A beat before setting off, so the decision can be read.
    Pausing,
    Fighting,
    /// Gatherers working the room's nodes, one at a time.
    Gathering,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomState {
    Unexplored,
    /// Entered and dealt with (fought, or nothing to fight).
    Cleared,
    /// Slipped past the enemies.
    Sneaked,
    /// The leader decided against the detour.
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Expedition {
    pub spec: ExpeditionSpec,
    pub leader: CharId,
    /// Room the party is in, or walking away from.
    pub room: usize,
    pub target: Option<usize>,
    /// 0..1 along the passage to `target`.
    pub progress: f32,
    pub rooms: Vec<RoomState>,
    /// Side rooms: the room they were entered from (to walk back to).
    pub came_from: BTreeMap<usize, usize>,
    pub decided: BTreeSet<usize>,
    pub timer: f32,
    /// Nodes left to gather in this room: (flat node slot, node id, gatherer).
    pub gather_queue: Vec<(usize, String, CharId)>,
    pub rooms_entered: u32,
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
    if spec.leader.is_some_and(|l| !spec.party.contains(&l)) {
        return Err("the leader must be in the party".into());
    }
    if d.kind == DungeonKind::Raid && world.lockouts.get(&d.id).is_some_and(|&day| day > world.day()) {
        return Err(format!("{} is locked until the weekly reset", d.name));
    }
    Ok(())
}

/// The leader's temperament, from their traits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Temperament {
    Greedy,
    Cautious,
    Reckless,
    Steady,
}

pub fn temperament(world: &World, content: &ContentDb, who: CharId) -> Temperament {
    let has = |f| world.chars[who].traits.iter().any(|t| content.trait_has_flag(t, f));
    if has(TraitFlag::LootHungry) {
        Temperament::Greedy
    } else if has(TraitFlag::Reckless) {
        Temperament::Reckless
    } else if has(TraitFlag::Cautious) {
        Temperament::Cautious
    } else {
        Temperament::Steady
    }
}

/// Expected harm from fighting `enemies` now: run a mock fight on a copy of the world.
/// Harm = average health lost + 0.5 per member downed + 3 if the fight is lost.
pub fn mock_fight(world: &World, content: &ContentDb, party: &[CharId], enemies: &[String], plan: &Plan) -> f32 {
    if enemies.is_empty() || party.is_empty() {
        return 0.0;
    }
    let mut copy = world.clone();
    copy.expedition = None;
    let mut b = Battle::new(&mut copy, content, "mock", party, enemies, plan);
    let mut steps = 0;
    while b.outcome.is_none() && steps < 20_000 {
        b.step();
        steps += 1;
    }
    let members: Vec<_> = b.units.iter().filter(|u| u.side == Side::Party).collect();
    let lost: f32 =
        members.iter().map(|u| 1.0 - (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0)).sum::<f32>() / members.len() as f32;
    let downed = members.iter().filter(|u| matches!(u.state, UnitState::Downed | UnitState::Dead)).count();
    let lose = if b.outcome == Some(Outcome::Victory) { 0.0 } else { 3.0 };
    lost + 0.5 * downed as f32 + lose
}

impl Expedition {
    pub fn start(world: &mut World, content: &ContentDb, spec: ExpeditionSpec) -> Result<Expedition, String> {
        validate(world, content, &spec)?;
        for &c in &spec.party {
            world.chars[c].activity = Activity::Expedition;
            crate::agents::leave(world, c);
        }
        crate::relations::apply_party_thoughts(world, content, &spec.party);
        let (supplies, packed) = crate::hall::pack(world, content, &spec.party);
        let d = &content.dungeons[&spec.dungeon];
        let leader = spec.leader.unwrap_or_else(|| {
            *spec.party.iter().max_by_key(|&&c| (world.chars[c].level, std::cmp::Reverse(c.to_u64()))).expect("party")
        });
        let names: Vec<String> = spec.party.iter().map(|&c| world.chars[c].name.clone()).collect();
        let text = format!("An expedition sets out for {}: {}.", d.name, names.join(", "));
        world.log(LogCategory::Combat, false, spec.party.clone(), text.clone());
        let mut e = Expedition {
            leader,
            room: 0,
            target: None,
            progress: 0.0,
            rooms: vec![RoomState::Unexplored; d.rooms.len()],
            came_from: BTreeMap::new(),
            decided: BTreeSet::from([0]),
            timer: 0.0,
            gather_queue: Vec::new(),
            rooms_entered: 0,
            battle: None,
            phase: Phase::Pausing,
            haul: BTreeMap::new(),
            log: vec![text],
            outcome: None,
            reports: Vec::new(),
            supplies,
            spec,
        };
        if !packed.is_empty() {
            e.log.push(format!("Packed: {packed}."));
        }
        let lname = world.chars[leader].name.clone();
        let temper = match temperament(world, content, leader) {
            Temperament::Greedy => "greedy: every side passage will be searched",
            Temperament::Cautious => "cautious: no fight that isn't worth it",
            Temperament::Reckless => "reckless: every fight will be picked",
            Temperament::Steady => "steady: detours if the loot is worth the risk",
        };
        e.log.push(format!("{lname} leads ({temper})."));
        e.enter_room(world, content, 0);
        Ok(e)
    }

    fn dungeon<'a>(&self, content: &'a ContentDb) -> &'a DungeonDef {
        &content.dungeons[&self.spec.dungeon]
    }

    fn alive_party(&self, world: &World) -> Vec<CharId> {
        self.spec.party.iter().copied().filter(|&c| world.chars[c].is_active()).collect()
    }

    fn leader_name(&self, world: &World) -> String {
        world.name(self.leader)
    }

    /// One step: a combat tick, `dt` of walking or gathering, or a phase change.
    pub fn advance(&mut self, world: &mut World, content: &ContentDb) {
        let dt = content.balance.combat.dt;
        match self.phase {
            Phase::Done => {}
            Phase::Pausing => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    if self.target.is_some() {
                        self.phase = Phase::Walking;
                    } else {
                        self.next_move(world, content);
                    }
                }
            }
            Phase::Walking => {
                let Some(to) = self.target else { return self.next_move(world, content) };
                let d = self.dungeon(content);
                let (a, b) = (d.rooms[self.room].pos, d.rooms[to].pos);
                let len = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt().max(1.0);
                self.progress += content.balance.delve.walk_speed * dt / len;
                if self.progress >= 1.0 {
                    self.room = to;
                    self.target = None;
                    self.progress = 0.0;
                    if self.rooms[to] == RoomState::Unexplored {
                        self.enter_room(world, content, to);
                    } else {
                        self.next_move(world, content);
                    }
                }
            }
            Phase::Gathering => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    if let Some((slot, node, who)) = self.gather_queue.first().cloned() {
                        self.gather_queue.remove(0);
                        self.gather(world, content, slot, &node, who);
                    }
                    if self.gather_queue.is_empty() {
                        self.next_move(world, content);
                    } else {
                        self.timer = content.balance.delve.gather_seconds;
                    }
                }
            }
            Phase::Fighting => {
                let b = self.battle.as_mut().expect("fighting has a battle");
                b.step();
                if b.outcome.is_some() {
                    self.end_fight(world, content);
                }
            }
        }
    }

    fn enter_room(&mut self, world: &mut World, content: &ContentDb, i: usize) {
        let r = self.dungeon(content).rooms[i].clone();
        self.rooms_entered += 1;
        self.log.push(format!("The party enters {}.", r.name.to_lowercase()));
        if r.enemies.is_empty() {
            self.rooms[i] = RoomState::Cleared;
            return self.room_actions(world, content, i);
        }
        let leader = self.leader_name(world);
        if r.avoidable && temperament(world, content, self.leader) != Temperament::Reckless {
            let party = self.alive_party(world);
            let harm = mock_fight(world, content, &party, &r.enemies, &self.spec.plan) * self.noise(world, content);
            let cautious = temperament(world, content, self.leader) == Temperament::Cautious;
            if cautious || harm > content.balance.delve.sneak_danger {
                let bal = &content.balance.delve;
                let rogues = party.iter().filter(|&&c| world.chars[c].class == "rogue").count();
                let p = (bal.sneak_base + bal.sneak_per_rogue * rogues as f32).min(bal.sneak_max);
                if world.rng.chance(p) {
                    self.log.push(format!(
                        "{leader} signals for silence: the party creeps past the {} without a fight.",
                        enemy_names(content, &r.enemies)
                    ));
                    self.rooms[i] = RoomState::Sneaked;
                    return self.next_move(world, content);
                }
                self.log.push(format!("{leader} tries to sneak past, but the party is spotted!"));
            }
        }
        self.begin_fight(world, content, i);
    }

    fn noise(&self, world: &mut World, content: &ContentDb) -> f32 {
        let n = content.balance.delve.danger_noise;
        world.rng.range_f(1.0 - n, 1.0 + n)
    }

    fn begin_fight(&mut self, world: &mut World, content: &ContentDb, i: usize) {
        let r = &self.dungeon(content).rooms[i];
        let party = self.alive_party(world);
        self.battle = Some(Battle::new(world, content, &r.name, &party, &r.enemies, &self.spec.plan));
        self.phase = Phase::Fighting;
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
        if outcome != Some(Outcome::Victory) || self.alive_party(world).is_empty() {
            return self.finish(world, content, outcome.unwrap_or(Outcome::Retreat));
        }
        self.rooms[self.room] = RoomState::Cleared;
        let alive = self.alive_party(world);
        let kits = crate::hall::use_repair_kits(world, content, &alive, &mut self.supplies);
        if kits > 0 {
            self.log.push(format!("Used {kits} repair kit(s) after the fight."));
        }
        self.room_actions(world, content, self.room);
    }

    /// After a room is cleared: open its cache, then gather its nodes (or move on).
    fn room_actions(&mut self, world: &mut World, content: &ContentDb, i: usize) {
        let d = self.dungeon(content).clone();
        let r = &d.rooms[i];
        if r.gold.1 > 0 {
            let g = world.rng.range_i(r.gold.0, r.gold.1);
            world.gold += g;
            self.log.push(format!("Found a cache in {}: {g} gold.", r.name.to_lowercase()));
        }
        let alive = self.alive_party(world);
        self.gather_queue = d
            .node_slots()
            .into_iter()
            .enumerate()
            .filter(|(_, (room, _))| *room == i)
            .filter_map(|(slot, (_, node))| {
                let who = *self.spec.gatherers.get(&node).filter(|g| alive.contains(g))?;
                Some((slot, node, who))
            })
            .collect();
        if self.gather_queue.is_empty() {
            self.next_move(world, content);
        } else {
            self.phase = Phase::Gathering;
            self.timer = content.balance.delve.gather_seconds;
        }
    }

    fn gather(&mut self, world: &mut World, content: &ContentDb, slot: usize, node: &str, g: CharId) {
        let d = self.dungeon(content).clone();
        let key = (d.id.clone(), slot);
        let ndef = &content.nodes[node];
        if world.destroyed_nodes.get(&key).is_some_and(|&until| until > world.day()) {
            self.log.push(format!("The {} lies in ruins until the weekly reset.", ndef.name.to_lowercase()));
            return;
        }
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
            crate::injury::injure(world, content, g, "deep_cut", &format!("ambushed while gathering in {}", d.name));
            self.log.push(format!("{gname} was ambushed while gathering."));
        }
    }

    /// Decide where to go next: side passages first (weighed by the leader), then back the
    /// way they came out of a side branch, then on toward the goal. Clearing the goal ends it.
    fn next_move(&mut self, world: &mut World, content: &ContentDb) {
        let d = self.dungeon(content).clone();
        let goal = d.goal(&content.enemies);
        if self.room == goal && self.rooms[goal] == RoomState::Cleared {
            return self.finish(world, content, Outcome::Victory);
        }
        let main = d.main_path(&content.enemies);
        for c in d.neighbors(self.room) {
            if self.decided.contains(&c) || main.contains(&c) {
                continue;
            }
            self.decided.insert(c);
            let (go, why) = self.weigh_detour(world, content, &d, &main, c);
            self.log.push(why);
            if go {
                self.came_from.insert(c, self.room);
                return self.set_off(content, c);
            }
            self.rooms[c] = RoomState::Skipped;
        }
        if let Some(&back) = self.came_from.get(&self.room) {
            return self.set_off(content, back);
        }
        let at = main.iter().position(|&r| r == self.room).unwrap_or(0);
        match main.get(at + 1) {
            Some(&next) => {
                self.decided.insert(next);
                self.set_off(content, next)
            }
            None => self.finish(world, content, Outcome::Victory),
        }
    }

    fn set_off(&mut self, content: &ContentDb, to: usize) {
        self.target = Some(to);
        self.progress = 0.0;
        self.phase = Phase::Pausing;
        self.timer = content.balance.delve.pause_seconds;
    }

    /// Should the party take the side passage to room `c`? Weighs everything beyond it
    /// (rooms reachable without the main route): loot they can carry off against harm.
    fn weigh_detour(
        &self,
        world: &mut World,
        content: &ContentDb,
        d: &DungeonDef,
        main: &[usize],
        c: usize,
    ) -> (bool, String) {
        let mut branch = vec![c];
        let mut i = 0;
        while i < branch.len() {
            for n in d.neighbors(branch[i]) {
                if !main.contains(&n) && !branch.contains(&n) && n != self.room {
                    branch.push(n);
                }
            }
            i += 1;
        }
        let party = self.alive_party(world);
        let slots = d.node_slots();
        let mut loot = 0.0f32;
        let mut fights = 0;
        let mut harm = 0.0f32;
        for &r in &branch {
            let room = &d.rooms[r];
            loot += (room.gold.0 + room.gold.1) as f32 / 2.0;
            for (slot, (sr, node)) in slots.iter().enumerate() {
                let gatherer = self.spec.gatherers.get(node).filter(|g| party.contains(g));
                let destroyed = world.destroyed_nodes.get(&(d.id.clone(), slot)).is_some_and(|&u| u > world.day());
                if *sr == r && gatherer.is_some() && !destroyed {
                    let n = &content.nodes[node];
                    let avg = (n.yield_range.0 + n.yield_range.1) as f32 / 2.0;
                    loot += content.materials[&n.material].value as f32 * avg;
                    if let Some((m, p)) = &n.rare {
                        loot += content.materials[m].value as f32 * p;
                    }
                }
            }
            if !room.enemies.is_empty() {
                fights += 1;
                harm += mock_fight(world, content, &party, &room.enemies, &self.spec.plan);
            }
        }
        harm *= self.noise(world, content);
        let bal = &content.balance.delve;
        let temper = temperament(world, content, self.leader);
        let (greed, caution) = match temper {
            Temperament::Greedy => (bal.greed_mult, 1.0),
            Temperament::Cautious => (1.0, bal.caution_mult),
            Temperament::Reckless => (1.0, 0.0),
            Temperament::Steady => (1.0, 1.0),
        };
        let worth = loot * greed - harm * bal.danger_gold * caution;
        let leader = self.leader_name(world);
        let room = &d.rooms[c];
        let name = room.name.to_lowercase();
        let seen = if room.hint.is_empty() { String::new() } else { format!(" ({})", room.hint) };
        let go = (loot > 0.0 && worth > 0.0) || (temper == Temperament::Reckless && fights > 0);
        let why = match (go, temper) {
            (true, Temperament::Greedy) => format!("{leader} insists on searching {name}{seen}."),
            (true, Temperament::Reckless) if loot <= 0.0 => format!("{leader} wants a fight and charges into {name}."),
            (true, _) => format!("{leader} decides {name} is worth the detour{seen}."),
            (false, _) if loot <= 0.0 => format!("The party passes {name} by: nothing worth the detour{seen}."),
            (false, Temperament::Cautious) => format!("{leader} won't risk {name} for so little{seen}."),
            (false, _) => format!("{leader} judges {name} not worth the risk{seen}."),
        };
        (go, why)
    }

    /// Hours the hall clock moves on while they were away.
    pub fn hours_away(&self, content: &ContentDb) -> u64 {
        content.balance.professions.expedition_hours
            + (self.rooms_entered as f32 * content.balance.delve.hours_per_room).round() as u64
    }

    fn finish(&mut self, world: &mut World, content: &ContentDb, outcome: Outcome) {
        self.phase = Phase::Done;
        self.outcome = Some(outcome);
        self.target = None;
        let d = self.dungeon(content);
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

    /// Where the party is on the map (meters), and which way it faces.
    pub fn party_pos(&self, content: &ContentDb) -> ((f32, f32), (f32, f32)) {
        let d = self.dungeon(content);
        let a = d.rooms[self.room].pos;
        match self.target {
            Some(t) => {
                let b = d.rooms[t].pos;
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = (dx * dx + dy * dy).sqrt().max(0.001);
                let p = if self.phase == Phase::Walking { self.progress } else { 0.0 };
                ((a.0 + dx * p, a.1 + dy * p), (dx / len, dy / len))
            }
            None => (a, (1.0, 0.0)),
        }
    }
}

fn enemy_names(content: &ContentDb, enemies: &[String]) -> String {
    let mut names: Vec<String> = enemies.iter().map(|e| content.enemies[e].name.to_lowercase()).collect();
    names.dedup();
    names.join(" and ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{NewGame, Sim};
    use std::sync::Arc;

    fn setup(seed: u64, levels: (u32, u32)) -> (Arc<ContentDb>, Sim) {
        let content = Arc::new(ContentDb::builtin());
        let mut sim = Sim::new(content.clone(), &NewGame { seed, level_range: levels, ..Default::default() });
        for id in sim.world.active_ids() {
            if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
                let _ = crate::specs::set_spec(&mut sim.world, &content, id, &p, false);
            }
        }
        (content, sim)
    }

    fn miner_party(sim: &Sim) -> (CharId, Vec<CharId>) {
        let miner = sim
            .world
            .active_ids()
            .into_iter()
            .max_by_key(|&c| professions::skill(&sim.world.chars[c], "mining").level)
            .unwrap();
        let mut party = vec![miner];
        party.extend(sim.world.active_ids().into_iter().filter(|&c| c != miner).take(4));
        (miner, party)
    }

    #[test]
    fn dungeon_run_walks_the_map_fights_and_gathers() {
        let (content, mut sim) = setup(4, (18, 20));
        let (miner, party) = miner_party(&sim);
        let gatherers = ["copper_vein", "iron_vein", "emberite_vein"].iter().map(|n| (n.to_string(), miner)).collect();
        let spec =
            ExpeditionSpec { dungeon: "ember_mines".into(), party, plan: Plan::default(), gatherers, leader: None };
        let mut e = Expedition::start(&mut sim.world, &content, spec).unwrap();
        let mut walked = false;
        while e.phase != Phase::Done {
            e.advance(&mut sim.world, &content);
            walked |= e.phase == Phase::Walking;
        }
        assert!(walked);
        assert!(!e.reports.is_empty());
        if e.outcome == Some(Outcome::Victory) {
            let d = &content.dungeons["ember_mines"];
            let goal = d.goal(&content.enemies);
            assert_eq!(e.rooms[goal], RoomState::Cleared);
            for r in d.main_path(&content.enemies) {
                assert!(matches!(e.rooms[r], RoomState::Cleared | RoomState::Sneaked), "{:?}", e.log);
            }
            assert!(!e.haul.is_empty(), "a level-50+ miner should bring something home: {:?}", e.log);
        }
        assert!(sim.world.chars.values().all(|c| c.activity != Activity::Expedition));
    }

    #[test]
    fn greedy_leaders_search_more_than_cautious_ones() {
        let explored = |flag_trait: &str| {
            let (content, mut sim) = setup(11, (18, 20));
            let (miner, party) = miner_party(&sim);
            let leader = party[1];
            let t = &mut sim.world.chars[leader].traits;
            t.retain(|t| !["greedy", "coward", "brave", "hothead"].contains(&t.as_str()));
            t.push(flag_trait.to_string());
            sim.world.chars[leader].level = 30;
            let gatherers = content.nodes.keys().map(|n| (n.clone(), miner)).collect();
            let spec = ExpeditionSpec {
                dungeon: "ember_mines".into(),
                party,
                plan: Plan::default(),
                gatherers,
                leader: Some(leader),
            };
            let mut e = Expedition::start(&mut sim.world, &content, spec).unwrap();
            e.run_to_end(&mut sim.world, &content);
            (e.rooms.iter().filter(|r| **r == RoomState::Skipped).count(), e.log)
        };
        let (greedy_skips, glog) = explored("greedy");
        let (cautious_skips, clog) = explored("coward");
        assert!(greedy_skips <= cautious_skips, "greedy {glog:?}\ncautious {clog:?}");
        assert!(glog.iter().any(|l| l.contains("insists on searching")), "{glog:?}");
    }

    #[test]
    fn mock_fights_rate_bosses_as_more_dangerous_than_trash() {
        let (content, sim) = setup(2, (14, 15));
        let party: Vec<CharId> = sim.world.active_ids().into_iter().take(5).collect();
        let trash = mock_fight(&sim.world, &content, &party, &["cinder_imp".into()], &Plan::default());
        let boss = mock_fight(&sim.world, &content, &party, &["forgemaster_ulgrin".into()], &Plan::default());
        assert!(boss > trash, "boss {boss} vs trash {trash}");
    }
}
