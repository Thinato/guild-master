//! A guild member (or child, or the dead): the simulated person.

use serde::{Deserialize, Serialize};
use slotmap::{Key, KeyData};
use std::collections::BTreeMap;

use crate::content::{Activity, Need};

slotmap::new_key_type! {
    pub struct CharId;
}

impl CharId {
    /// Stable integer form for the engine bridge and logs.
    pub fn to_u64(self) -> u64 {
        self.data().as_ffi()
    }
    pub fn from_u64(v: u64) -> CharId {
        KeyData::from_ffi(v).into()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LifeStatus {
    /// Adult guild member.
    Active,
    /// Growing up in the nursery; joins as a recruit when old enough.
    Child,
    Dead {
        day: i64,
        cause: String,
    },
    /// Quit, defected or ran off with the loot.
    Departed {
        day: i64,
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thought {
    pub id: String,
    /// Another character the thought is about ("Grouped with {other}").
    pub other: Option<CharId>,
    /// Mood value of one stack, after trait scaling.
    pub mood: f32,
    pub stacks: u32,
    /// None for situational thoughts (recomputed every hour).
    pub expires: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveEffect {
    pub id: String,
    pub expires: u64,
    /// Multiplier on the effect's modifiers (e.g. a zealot's stronger blessing).
    pub power: f32,
}

/// Sworn vengeance against whoever killed a loved one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vendetta {
    pub enemy: String,
    pub victim: CharId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Character {
    pub name: String,
    pub family_name: String,
    pub birth_day: i64,
    pub class: String,
    pub level: u32,
    pub xp: f32,
    pub spec: Option<String>,
    pub preferred_spec: Option<String>,
    pub hated_spec: Option<String>,
    /// How many times the guild master forced them into a spec they did not want.
    pub spec_forced_count: u32,
    pub traits: Vec<String>,
    pub needs: BTreeMap<Need, f32>,
    pub thoughts: Vec<Thought>,
    pub effects: Vec<ActiveEffect>,
    pub mood: f32,
    pub status: LifeStatus,
    pub activity: Activity,
    pub parents: Vec<CharId>,
    pub god: Option<String>,
    /// Favor with their god, -100..100.
    pub favor: f32,
    /// Boss or faction that killed them (vengeance for their kin).
    pub died_to: Option<String>,
    pub funeral_held: bool,
    pub vendetta: Option<Vendetta>,
    pub injuries: Vec<crate::injury::Injury>,
    pub equipment: BTreeMap<crate::content::Slot, crate::items::ItemId>,
    pub loot_count: u32,
    pub joined_day: i64,
    pub professions: BTreeMap<String, crate::professions::ProfSkill>,
    /// Work grid: profession -> priority (1 = highest, 0/absent = never).
    pub work_priority: BTreeMap<String, u8>,
    /// Fame as a crafter.
    pub renown: u32,
    pub sulk_until: u64,
    pub last_break_day: i64,
}

impl Character {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.name, self.family_name)
    }

    pub fn is_active(&self) -> bool {
        self.status == LifeStatus::Active
    }

    pub fn is_alive(&self) -> bool {
        matches!(self.status, LifeStatus::Active | LifeStatus::Child)
    }

    pub fn has_trait(&self, id: &str) -> bool {
        self.traits.iter().any(|t| t == id)
    }

    pub fn need(&self, n: Need) -> f32 {
        self.needs.get(&n).copied().unwrap_or(1.0)
    }

    pub fn has_effect(&self, id: &str) -> bool {
        self.effects.iter().any(|e| e.id == id)
    }

    pub fn thought_mood(t: &Thought, stack_mult: f32) -> f32 {
        t.mood * (1.0 + (t.stacks.saturating_sub(1)) as f32 * stack_mult)
    }
}
