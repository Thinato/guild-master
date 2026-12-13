//! The simulation facade: content + world, fixed hourly tick, commands in.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::calendar::HOURS_PER_DAY;
use crate::character::CharId;
use crate::content::{Activity, ContentDb};
use crate::generate::{self, Spawn};
use crate::world::World;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewGame {
    pub seed: u64,
    pub guild_size: usize,
    pub level_range: (u32, u32),
    pub starting_gold: i64,
    pub storyteller: String,
    pub guild_name: String,
    #[serde(default)]
    pub save_mode: crate::save::SaveMode,
}

impl Default for NewGame {
    fn default() -> Self {
        NewGame {
            seed: 1,
            guild_size: 12,
            level_range: (10, 15),
            starting_gold: 500,
            storyteller: "chronicler".into(),
            guild_name: "The Lantern Company".into(),
            save_mode: crate::save::SaveMode::ReloadAnytime,
        }
    }
}

/// Player commands. Character ids are `CharId::to_u64` values.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Command {
    SetSpec {
        who: u64,
        spec: String,
    },
    HoldFuneral {
        who: u64,
    },
    SetLootPolicy {
        policy: crate::loot::LootPolicy,
    },
    AssignLoot {
        item: u64,
        to: u64,
    },
    RepairGear,
    SetWorkPriority {
        who: u64,
        profession: String,
        priority: u8,
    },
    AddWorkOrder {
        recipe: String,
        target: crate::professions::OrderTarget,
    },
    CancelWorkOrder {
        recipe: String,
    },
    EquipItem {
        item: u64,
        who: u64,
    },
    /// Hand every unused vault item to the member it upgrades most.
    AutoEquipVault,
    BuildRoom {
        kind: String,
        x: i32,
        y: i32,
    },
    UpgradeRoom {
        room: u32,
    },
    DemolishRoom {
        room: u32,
    },
    MoveRoom {
        room: u32,
        x: i32,
        y: i32,
    },
    /// Supplies packed per party member (0 = don't pack).
    SetPacking {
        material: String,
        per_member: u32,
    },
    SetWage {
        gold: i64,
    },
    StartExpedition {
        spec: ExpeditionCommand,
    },
    /// Orders during an expedition fight.
    CombatOrder {
        order: crate::combat::Order,
    },
}

/// An expedition request with plain integer ids (for the engine bridge).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpeditionCommand {
    pub dungeon: String,
    pub party: Vec<u64>,
    #[serde(default)]
    pub interrupter: Option<u64>,
    #[serde(default)]
    pub cooldowns_at: Option<f32>,
    /// node id -> gatherer
    #[serde(default)]
    pub gatherers: std::collections::BTreeMap<String, u64>,
    /// Who leads (default: the highest level).
    #[serde(default)]
    pub leader: Option<u64>,
}

impl ExpeditionCommand {
    pub fn to_spec(&self) -> crate::expedition::ExpeditionSpec {
        crate::expedition::ExpeditionSpec {
            dungeon: self.dungeon.clone(),
            party: self.party.iter().map(|&p| CharId::from_u64(p)).collect(),
            plan: crate::combat::Plan {
                interrupter: self.interrupter.map(CharId::from_u64),
                cooldowns_at: self.cooldowns_at,
            },
            gatherers: self.gatherers.iter().map(|(k, &v)| (k.clone(), CharId::from_u64(v))).collect(),
            leader: self.leader.map(CharId::from_u64),
        }
    }
}

pub struct Sim {
    pub content: Arc<ContentDb>,
    pub world: World,
}

impl Sim {
    pub fn new(content: Arc<ContentDb>, opts: &NewGame) -> Sim {
        let mut world = World::new(opts.seed);
        world.gold = opts.starting_gold;
        world.guild_name = opts.guild_name.clone();
        world.save_mode = opts.save_mode;
        crate::hall::init(&mut world, &content);
        crate::storyteller::init(&mut world, &content, &opts.storyteller).unwrap_or_else(|_| {
            crate::storyteller::init(&mut world, &content, "chronicler").expect("default storyteller")
        });
        let spawn = Spawn { level_range: opts.level_range, ..Spawn::adult(1) };
        let pairs = content.balance.life.starting_sibling_pairs.min(opts.guild_size / 2);
        for _ in 0..opts.guild_size - pairs {
            generate::spawn_random(&mut world, &content, &spawn);
        }
        for i in 0..pairs {
            let of = world.active_ids()[i * 3];
            crate::life::spawn_sibling(&mut world, &content, of, opts.level_range);
        }
        // Founding specialists, so the rare node and its recipes are within reach.
        let members = world.active_ids();
        for (i, (prof, (lo, hi), passion)) in content.balance.professions.starting_specialists.iter().enumerate() {
            if let Some(&m) = members.get(i * 2 + 1) {
                let level = world.rng.range_i(*lo as i64, *hi as i64) as u32;
                let c = &mut world.chars[m];
                c.professions.insert(prof.clone(), crate::professions::ProfSkill { level, xp: 0.0, passion: *passion });
                c.work_priority.clear();
                crate::professions::default_priorities(&content, c);
            }
        }
        for id in world.active_ids() {
            crate::items::starter_kit(&mut world, &content, id);
            // Founding members are veterans of the guild, not newcomers, and arrive already
            // playing the spec they prefer (the player can respec them).
            world.chars[id].joined_day = -world.rng.range_i(60, 600);
            if world.chars[id].level >= content.balance.specs.unlock_level {
                world.chars[id].spec = world.chars[id].preferred_spec.clone();
            }
        }
        world.tick = content.balance.calendar.start_hour;
        let mut sim = Sim { content, world };
        for id in sim.world.active_ids() {
            crate::mood::refresh(&mut sim.world, &sim.content, id);
        }
        sim.place_everyone();
        sim
    }

    /// Put everyone where the current hour's schedule says (without spending the hour).
    fn place_everyone(&mut self) {
        let (w, c) = (&mut self.world, &*self.content);
        let scheduled = c.balance.schedule[(w.tick % HOURS_PER_DAY) as usize];
        for id in w.active_ids() {
            w.chars[id].activity = scheduled;
        }
        crate::places::assign(w, c);
        for id in w.active_ids() {
            if w.chars[id].activity == Activity::Work {
                crate::places::place_worker(w, c, id, &crate::professions::WorkDone::Chores);
            }
        }
    }

    pub fn apply(&mut self, cmd: Command) -> Result<(), String> {
        let (w, c) = (&mut self.world, &*self.content);
        match cmd {
            Command::SetSpec { who, spec } => crate::specs::set_spec(w, c, CharId::from_u64(who), &spec, true),
            Command::HoldFuneral { who } => crate::life::hold_funeral(w, c, CharId::from_u64(who)),
            Command::SetLootPolicy { policy } => {
                w.loot_policy = policy;
                Ok(())
            }
            Command::AssignLoot { item, to } => {
                crate::loot::assign(w, c, crate::items::ItemId::from_u64(item), CharId::from_u64(to))
            }
            Command::RepairGear => {
                crate::items::repair_all(w, c);
                Ok(())
            }
            Command::SetWorkPriority { who, profession, priority } => {
                if !c.professions.contains_key(&profession) {
                    return Err(format!("unknown profession {profession}"));
                }
                let ch = w.chars.get_mut(CharId::from_u64(who)).ok_or("no such character")?;
                ch.work_priority.insert(profession, priority);
                Ok(())
            }
            Command::AddWorkOrder { recipe, target } => {
                if !c.recipes.contains_key(&recipe) {
                    return Err(format!("unknown recipe {recipe}"));
                }
                w.work_orders.retain(|o| o.recipe != recipe);
                w.work_orders.push(crate::professions::WorkOrder { recipe, target, done: 0 });
                Ok(())
            }
            Command::CancelWorkOrder { recipe } => {
                w.work_orders.retain(|o| o.recipe != recipe);
                Ok(())
            }
            Command::EquipItem { item, who } => {
                let (item, who) = (crate::items::ItemId::from_u64(item), CharId::from_u64(who));
                if !w.items.contains_key(item) || !w.chars.contains_key(who) {
                    return Err("no such item or character".into());
                }
                if !crate::items::can_use(w, c, who, item) {
                    return Err(format!("{} cannot use that", w.chars[who].name));
                }
                if let Some(prev) = w.items[item].owner.filter(|&p| p != who) {
                    w.chars[prev].equipment.retain(|_, i| *i != item);
                }
                crate::items::equip(w, c, who, item);
                Ok(())
            }
            Command::BuildRoom { kind, x, y } => crate::hall::build(w, c, &kind, x, y).map(|_| ()),
            Command::UpgradeRoom { room } => crate::hall::upgrade(w, c, room),
            Command::DemolishRoom { room } => crate::hall::demolish(w, c, room),
            Command::MoveRoom { room, x, y } => crate::hall::move_room(w, c, room, x, y),
            Command::SetPacking { material, per_member } => {
                if c.materials.get(&material).and_then(|m| m.supply).is_none() {
                    return Err(format!("{material} is not a supply"));
                }
                w.packing.insert(material, per_member);
                Ok(())
            }
            Command::SetWage { gold } => {
                w.wage = gold.max(0);
                Ok(())
            }
            Command::AutoEquipVault => {
                crate::items::auto_equip_vault(w, c);
                Ok(())
            }
            Command::StartExpedition { spec } => {
                let e = crate::expedition::Expedition::start(w, c, spec.to_spec())?;
                w.expedition = Some(e);
                Ok(())
            }
            Command::CombatOrder { order } => {
                let b = w.expedition.as_mut().and_then(|e| e.battle.as_mut()).ok_or("no fight in progress")?;
                b.order(order);
                Ok(())
            }
        }
    }

    /// Advance one in-game hour.
    pub fn tick(&mut self) {
        let (w, c) = (&mut self.world, &*self.content);
        if w.expedition.is_some() {
            return; // the hall waits while the party is in the dungeon
        }
        w.tick += 1;
        let hour = (w.tick % HOURS_PER_DAY) as usize;
        let scheduled = c.balance.schedule[hour];
        for id in w.active_ids() {
            let laid_up = crate::injury::is_laid_up(w, c, id);
            let ch = &mut w.chars[id];
            if laid_up && ch.activity != Activity::Expedition {
                ch.activity = Activity::Recovering;
            } else if !matches!(ch.activity, Activity::Expedition | Activity::Sulking) {
                ch.activity = scheduled;
            }
        }
        crate::places::assign(w, c);
        for id in w.active_ids() {
            crate::mood::update_needs(w, c, id);
            if w.chars[id].activity == Activity::Work {
                let done = crate::professions::work_hour(w, c, id);
                crate::places::place_worker(w, c, id, &done);
            }
            if w.chars[id].activity == Activity::Pray {
                let temple = crate::hall::restore_mult(w, c, Activity::Pray);
                crate::faith::deed(w, c, id, crate::content::Deed::Pray, temple);
            }
            if w.chars[id].activity == Activity::Train && w.chars[id].level < c.balance.levels.training_level_cap {
                let yard = crate::hall::restore_mult(w, c, Activity::Train);
                crate::levels::grant_xp(w, c, id, c.balance.levels.training_xp_per_hour * yard);
            }
            crate::mood::refresh(w, c, id);
        }
        crate::storyteller::mental_breaks(w, c);
        if scheduled == Activity::Socialize {
            crate::social::socialize_hour(w, c);
        }
        if hour == 0 {
            crate::life::daily(w, c);
            crate::faith::daily(w, c);
            crate::injury::daily(w, c);
            crate::professions::daily_medicine(w, c);
            crate::storyteller::daily(w, c);
            crate::hall::daily(w, c);
        }
    }

    pub fn run_hours(&mut self, hours: u64) {
        for _ in 0..hours {
            self.tick();
        }
    }

    pub fn run_days(&mut self, days: u64) {
        self.run_hours(days * HOURS_PER_DAY);
    }

    /// Step the current expedition by one combat tick (or phase change). When it finishes,
    /// the world clock advances by the expedition's duration and it is cleared.
    pub fn step_expedition(&mut self) {
        let (w, c) = (&mut self.world, &*self.content);
        let Some(mut e) = w.expedition.take() else { return };
        e.advance(w, c);
        let done = e.phase == crate::expedition::Phase::Done;
        if done {
            w.last_expedition_log = e.log.clone();
        }
        w.expedition = Some(e);
        if done {
            let hours = e_hours(w, c);
            w.expedition = None;
            self.run_hours(hours);
        }
    }

    /// Run a whole expedition headless; returns its final state.
    pub fn run_expedition(
        &mut self,
        spec: crate::expedition::ExpeditionSpec,
    ) -> Result<crate::expedition::Expedition, String> {
        let (w, c) = (&mut self.world, &*self.content);
        let mut e = crate::expedition::Expedition::start(w, c, spec)?;
        e.run_to_end(w, c);
        w.last_expedition_log = e.log.clone();
        let hours = e.hours_away(c);
        self.run_hours(hours);
        Ok(e)
    }

    pub fn date_string(&self) -> String {
        crate::calendar::format(&self.content.balance.calendar, self.world.tick)
    }
}

fn e_hours(w: &World, c: &ContentDb) -> u64 {
    w.expedition.as_ref().map_or(c.balance.professions.expedition_hours, |e| e.hours_away(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(sim: &Sim) -> String {
        sim.world
            .chars
            .values()
            .map(|c| format!("{}:{}:{:.3}:{:.1}", c.name, c.level, c.xp, c.mood))
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn deterministic_from_seed() {
        let content = Arc::new(ContentDb::builtin());
        let opts = NewGame { seed: 42, ..Default::default() };
        let mut a = Sim::new(content.clone(), &opts);
        let mut b = Sim::new(content, &opts);
        a.run_days(10);
        b.run_days(10);
        assert_eq!(digest(&a), digest(&b));
    }

    #[test]
    fn thirty_days_keeps_people_fed_and_sane() {
        let content = Arc::new(ContentDb::builtin());
        let mut sim = Sim::new(content, &NewGame::default());
        sim.run_days(30);
        for c in sim.world.chars.values().filter(|c| c.is_active()) {
            assert!(c.mood > 20.0, "{} mood {} with {:?}", c.name, c.mood, c.thoughts);
            assert!(!c.thoughts.iter().any(|t| t.id == "starving"), "{} is starving", c.name);
        }
    }
}
