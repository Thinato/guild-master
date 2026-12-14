//! All mutable game state. Serializable; content lives separately in `ContentDb`.

use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

use crate::character::{ActiveEffect, CharId, Character, Thought};
use crate::content::ContentDb;
use crate::rng::Rng;
use crate::stats::{self, Domain, Stat};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LogCategory {
    Life,
    Mood,
    Level,
    Social,
    Family,
    Death,
    Faith,
    Combat,
    Loot,
    Craft,
    Story,
    Economy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub seq: u64,
    pub tick: u64,
    /// Letters are important events surfaced to the player; the rest go to the guild log.
    pub letter: bool,
    pub category: LogCategory,
    pub text: String,
    pub chars: Vec<CharId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct World {
    pub tick: u64,
    pub rng: Rng,
    pub chars: SlotMap<CharId, Character>,
    pub relations: crate::relations::Graph,
    pub tides: crate::faith::TideState,
    /// Worship from NPC guilds and the wider world beyond the base values (rival guilds, M7).
    pub npc_worship: std::collections::BTreeMap<String, f32>,
    pub gold: i64,
    pub items: SlotMap<crate::items::ItemId, crate::items::Item>,
    pub loot_policy: crate::loot::LootPolicy,
    /// Headless convenience: the master looter decides automatically (best upgrade).
    pub auto_loot: bool,
    pub pending_loot: Vec<crate::loot::PendingLoot>,
    pub dkp: std::collections::BTreeMap<CharId, i32>,
    pub officers: Vec<CharId>,
    pub bodies: Vec<crate::loot::Body>,
    pub stockpile: std::collections::BTreeMap<String, u32>,
    pub work_orders: Vec<crate::professions::WorkOrder>,
    /// Crafter -> (recipe, hours done).
    pub craft_progress: std::collections::BTreeMap<CharId, (String, f32)>,
    /// (dungeon, node index) -> day the destroyed node grows back.
    pub destroyed_nodes: std::collections::BTreeMap<(String, usize), i64>,
    /// Raid id -> day the lockout resets.
    pub lockouts: std::collections::BTreeMap<String, i64>,
    pub expedition: Option<crate::expedition::Expedition>,
    /// Log of the most recently finished expedition (for the report screen).
    pub last_expedition_log: Vec<String>,
    pub guild_name: String,
    pub save_mode: crate::save::SaveMode,
    pub rooms: Vec<crate::hall::Room>,
    pub next_room_id: u32,
    /// Weekly wage per member, in gold.
    pub wage: i64,
    /// Supplies packed per party member for expeditions (material -> count).
    pub packing: std::collections::BTreeMap<String, u32>,
    pub last_alert_day: i64,
    pub last_alert: String,
    /// Spoilage this week, reported on pay day.
    pub spoiled: std::collections::BTreeMap<String, u32>,
    pub story: crate::storyteller::StoryState,
    pub rivals: Vec<crate::storyteller::Rival>,
    /// Boss id -> (guild name, day) of the realm-first kill.
    pub realm_firsts: std::collections::BTreeMap<String, (String, i64)>,
    pub log: Vec<LogEntry>,
    pub next_log_seq: u64,
    /// Headless convenience: auto-assign preferred specs at the unlock level.
    pub auto_spec: bool,
    /// Minutes into the current hour (the hall lives minute by minute).
    #[serde(default)]
    pub minute: u32,
    /// Everyone at home: position, path and current job.
    #[serde(default)]
    pub agents: std::collections::BTreeMap<CharId, crate::agents::Agent>,
    /// Walking grid for the current room layout (rebuilt on demand, not saved).
    #[serde(skip)]
    pub nav: Option<std::sync::Arc<crate::nav::Nav>>,
    /// Wild site index -> (day, harvests that day).
    #[serde(default)]
    pub wild_harvests: std::collections::BTreeMap<usize, (i64, u32)>,
}

impl World {
    pub fn new(seed: u64) -> World {
        World {
            tick: 0,
            rng: Rng::new(seed),
            chars: SlotMap::with_key(),
            relations: Default::default(),
            tides: Default::default(),
            npc_worship: Default::default(),
            gold: 0,
            items: SlotMap::with_key(),
            loot_policy: crate::loot::LootPolicy::MasterLooter,
            auto_loot: false,
            pending_loot: Vec::new(),
            dkp: Default::default(),
            officers: Vec::new(),
            bodies: Vec::new(),
            stockpile: Default::default(),
            work_orders: Vec::new(),
            craft_progress: Default::default(),
            destroyed_nodes: Default::default(),
            lockouts: Default::default(),
            expedition: None,
            last_expedition_log: Vec::new(),
            guild_name: "The Guild".into(),
            save_mode: crate::save::SaveMode::ReloadAnytime,
            rooms: Vec::new(),
            next_room_id: 1,
            wage: 0,
            packing: Default::default(),
            last_alert_day: -1000,
            last_alert: String::new(),
            spoiled: Default::default(),
            story: Default::default(),
            rivals: Vec::new(),
            realm_firsts: Default::default(),
            log: Vec::new(),
            next_log_seq: 0,
            auto_spec: false,
            minute: 0,
            agents: Default::default(),
            nav: None,
            wild_harvests: Default::default(),
        }
    }

    pub fn day(&self) -> i64 {
        crate::calendar::day_of(self.tick)
    }

    pub fn log(&mut self, category: LogCategory, letter: bool, chars: Vec<CharId>, text: String) {
        self.log.push(LogEntry { seq: self.next_log_seq, tick: self.tick, letter, category, text, chars });
        self.next_log_seq += 1;
    }

    pub fn name(&self, id: CharId) -> String {
        self.chars.get(id).map(|c| c.name.clone()).unwrap_or_else(|| "someone".into())
    }

    /// Ids in deterministic (slot) order, filtered.
    pub fn ids_where(&self, f: impl Fn(&Character) -> bool) -> Vec<CharId> {
        self.chars.iter().filter(|(_, c)| f(c)).map(|(id, _)| id).collect()
    }

    pub fn active_ids(&self) -> Vec<CharId> {
        self.ids_where(Character::is_active)
    }

    /// Add a memory thought (or refresh/stack an existing one). `scale` multiplies its mood.
    pub fn add_thought_scaled(
        &mut self,
        content: &ContentDb,
        who: CharId,
        id: &str,
        other: Option<CharId>,
        scale: f32,
    ) {
        let def = content.thought(id);
        let now = self.tick;
        let Some(c) = self.chars.get_mut(who) else {
            return;
        };
        let duration = (def.days * 24.0) as u64;
        let expires = if def.days > 0.0 { Some(now + duration.max(1)) } else { None };
        if let Some(t) = c.thoughts.iter_mut().find(|t| t.id == id && t.other == other) {
            t.stacks = (t.stacks + 1).min(def.stack_limit);
            t.expires = expires;
            t.mood = def.mood * scale;
            return;
        }
        c.thoughts.push(Thought { id: id.to_string(), other, mood: def.mood * scale, stacks: 1, expires });
    }

    pub fn add_thought(&mut self, content: &ContentDb, who: CharId, id: &str, other: Option<CharId>) {
        self.add_thought_scaled(content, who, id, other, 1.0);
    }

    /// Add a memory thought with a custom duration in days (e.g. scaled by spec acceptance).
    pub fn add_thought_for_days(
        &mut self,
        content: &ContentDb,
        who: CharId,
        id: &str,
        other: Option<CharId>,
        days: f32,
    ) {
        self.add_thought(content, who, id, other);
        let now = self.tick;
        if let Some(t) = self.chars[who].thoughts.iter_mut().find(|t| t.id == id && t.other == other) {
            t.expires = Some(now + (days * 24.0).max(1.0) as u64);
        }
    }

    pub fn add_effect(&mut self, content: &ContentDb, who: CharId, id: &str, days: Option<f32>, power: f32) {
        let def = &content.effects[id];
        let expires = self.tick + (days.unwrap_or(def.days) * 24.0).max(1.0) as u64;
        let c = &mut self.chars[who];
        c.effects.retain(|e| e.id != id);
        c.effects.push(ActiveEffect { id: id.to_string(), expires, power });
    }

    /// Total modifier for a character's stat from every source (traits, effects, ...).
    pub fn stat(&self, content: &ContentDb, who: CharId, stat: Stat, domain: Option<Domain>) -> f32 {
        let Some(c) = self.chars.get(who) else {
            return 0.0;
        };
        let mut total = 0.0;
        for t in &c.traits {
            if let Some(def) = content.traits.get(t) {
                total += stats::sum(&def.modifiers, stat, domain);
            }
        }
        for e in &c.effects {
            if let Some(def) = content.effects.get(&e.id) {
                total += stats::sum(&def.modifiers, stat, domain) * e.power;
            }
        }
        total
            + crate::faith::tide_stat(self, content, stat, domain)
            + crate::injury::stat(self, content, who, stat, domain)
            + crate::items::gear_stat(self, content, who, stat, domain)
    }
}
