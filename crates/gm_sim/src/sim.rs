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
}

impl Default for NewGame {
    fn default() -> Self {
        NewGame { seed: 1, guild_size: 12, level_range: (6, 14), starting_gold: 500 }
    }
}

/// Player commands. Character ids are `CharId::to_u64` values.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Command {
    SetSpec { who: u64, spec: String },
    HoldFuneral { who: u64 },
    SetLootPolicy { policy: crate::loot::LootPolicy },
    AssignLoot { item: u64, to: u64 },
    RepairGear,
}

pub struct Sim {
    pub content: Arc<ContentDb>,
    pub world: World,
}

impl Sim {
    pub fn new(content: Arc<ContentDb>, opts: &NewGame) -> Sim {
        let mut world = World::new(opts.seed);
        world.gold = opts.starting_gold;
        let spawn = Spawn { level_range: opts.level_range, ..Spawn::adult(1) };
        let pairs = content.balance.life.starting_sibling_pairs.min(opts.guild_size / 2);
        for _ in 0..opts.guild_size - pairs {
            generate::spawn_random(&mut world, &content, &spawn);
        }
        for i in 0..pairs {
            let of = world.active_ids()[i * 3];
            crate::life::spawn_sibling(&mut world, &content, of, opts.level_range);
        }
        for id in world.active_ids() {
            crate::items::starter_kit(&mut world, &content, id);
            // Founding members are veterans of the guild, not newcomers.
            world.chars[id].joined_day = -world.rng.range_i(60, 600);
        }
        let mut sim = Sim { content, world };
        for id in sim.world.active_ids() {
            crate::mood::refresh(&mut sim.world, &sim.content, id);
        }
        sim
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
        }
    }

    /// Advance one in-game hour.
    pub fn tick(&mut self) {
        let (w, c) = (&mut self.world, &*self.content);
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
            crate::mood::update_needs(w, c, id);
            if w.chars[id].activity == Activity::Pray {
                crate::faith::deed(w, c, id, crate::content::Deed::Pray, 1.0);
            }
            if w.chars[id].activity == Activity::Train && w.chars[id].level < c.balance.levels.training_level_cap {
                crate::levels::grant_xp(w, c, id, c.balance.levels.training_xp_per_hour);
            }
            crate::mood::refresh(w, c, id);
        }
        if scheduled == Activity::Socialize {
            crate::social::socialize_hour(w, c);
        }
        if hour == 0 {
            crate::life::daily(w, c);
            crate::faith::daily(w, c);
            crate::injury::daily(w, c);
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

    pub fn date_string(&self) -> String {
        crate::calendar::format(&self.content.balance.calendar, self.world.tick)
    }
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
        for c in sim.world.chars.values() {
            assert!(c.mood > 20.0, "{} mood {} with {:?}", c.name, c.mood, c.thoughts);
            assert!(!c.thoughts.iter().any(|t| t.id == "starving"), "{} is starving", c.name);
        }
    }
}
