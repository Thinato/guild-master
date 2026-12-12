//! Content and balance definitions, loaded from RON files in `data/`.
//!
//! The default content set is embedded at compile time from `data/*.ron`; a folder with the
//! same file names can be loaded instead (mods, tuning without recompiling).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use crate::stats::{Modifier, Stat};

// ---------------------------------------------------------------------------------------------
// Shared enums

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Need {
    Rest,
    Food,
    Comfort,
    Social,
    Recognition,
    Faith,
}

impl Need {
    pub const ALL: [Need; 6] = [Need::Rest, Need::Food, Need::Comfort, Need::Social, Need::Recognition, Need::Faith];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Activity {
    Sleep,
    Eat,
    Work,
    Train,
    Socialize,
    Pray,
    Leisure,
    /// Away on an expedition; home schedule does not apply.
    Expedition,
    /// Recovering from injuries in the infirmary.
    Recovering,
    /// Sulking / refusing duties (minor mental break).
    Sulking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Role {
    Tank,
    Healer,
    Damage,
    Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ArmorType {
    Cloth,
    Leather,
    Mail,
    Plate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TraitFlag {
    NinjaLooter,
    PullsEarly,
    ClashesWithRivalFaiths,
    CannotBeBlessed,
    ImmuneToWrath,
    Cowardly,
    MocksCowards,
    NeverAcceptsSpec,
}

// ---------------------------------------------------------------------------------------------
// Balance

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Balance {
    pub calendar: CalendarBalance,
    pub mood: MoodBalance,
    pub needs: Vec<NeedDef>,
    pub schedule: Vec<Activity>,
    pub activity_restores: BTreeMap<Activity, Vec<(Need, f32)>>,
    pub levels: LevelBalance,
    pub specs: SpecBalance,
    pub social: SocialBalance,
    pub life: LifeBalance,
    pub faith: FaithBalance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaithBalance {
    pub favor_min: f32,
    pub favor_max: f32,
    pub start_favor: (f32, f32),
    pub favor_decay_per_day: f32,
    pub blessing_threshold: f32,
    pub blessing_chance: f32,
    pub blessing_favor_cost: f32,
    pub wrath_threshold: f32,
    pub wrath_chance: f32,
    pub crisis_threshold: f32,
    pub conversion_chance: f32,
    pub converted_favor: f32,
    pub zealot_friction: f32,
    pub same_faith_chat_bonus: f32,
    pub faithless_chance: f32,
    pub forgotten_dead_days: i64,
    pub hoard_gold_threshold: i64,
    pub tide_gods_min: usize,
    pub tide_gods_max: usize,
    pub omen_days: u32,
    pub hunger_exponent: f32,
    pub repeat_damping: f32,
    pub world_worship: BTreeMap<String, f32>,
}

/// Things characters do that gods care about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Deed {
    Heal,
    Kill,
    KillBoss,
    KillUndead,
    Duel,
    ChargeFirst,
    Retreat,
    LeaveWounded,
    Necromancy,
    Pray,
    RestDay,
    Rash,
    Waste,
    Funeral,
    Memorial,
    Desecrate,
    ForgottenDead,
    HoardGold,
    Trade,
    GiveLoot,
    Children,
    KinHarmony,
    KinFeud,
    Work(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GodDef {
    pub id: String,
    pub name: String,
    pub title: String,
    pub domains: Vec<crate::stats::Domain>,
    pub spec_tags: Vec<String>,
    pub worship_weight: f32,
    pub deeds: BTreeMap<Deed, f32>,
    pub blessings: Vec<String>,
    pub wrath: Vec<String>,
    pub tide_boon: Vec<Modifier>,
    pub tide_bane: Vec<Modifier>,
    pub omen: String,
}

/// What `b` is to `a` on the relationship edge (a, b).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RelKind {
    Parent,
    Child,
    Sibling,
    Partner,
    Friend,
    Rival,
    Mentor,
    Student,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialBalance {
    pub interaction_chance: f32,
    pub chemistry_weight: f32,
    pub warmth_weight: f32,
    pub chat_base: f32,
    pub noise: f32,
    pub argument_base: f32,
    pub argument_trait_weight: f32,
    pub argument_dislike_weight: f32,
    pub argument_penalty: f32,
    pub duel_opinion_threshold: f32,
    pub duel_chance: f32,
    pub mock_chance: f32,
    pub mock_penalty: f32,
    pub friend_threshold: f32,
    pub rival_threshold: f32,
    pub hysteresis: f32,
    pub drift_per_day: f32,
    pub kin_base: BTreeMap<RelKind, f32>,
    pub romance_threshold: f32,
    pub romance_chance_per_day: f32,
    pub favorite_partner_min: f32,
    pub avoid_partner_max: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifeBalance {
    pub adult_age: u32,
    pub fertile_min: u32,
    pub fertile_max: u32,
    pub birth_chance_per_day: f32,
    pub max_children: usize,
    pub old_age_start: u32,
    pub old_age_death_base: f32,
    pub old_age_death_growth: f32,
    pub accident_death_chance_per_day: f32,
    pub trait_inherit_chance: f32,
    pub class_inherit_chance: f32,
    pub guild_target_size: usize,
    pub applicant_chance_per_day: f32,
    pub applicant_relative_chance: f32,
    pub starting_sibling_pairs: usize,
    pub funeral_grief_mult: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarBalance {
    pub days_per_season: u32,
    pub seasons: Vec<String>,
    pub raid_week_days: u32,
    pub start_year: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoodBalance {
    pub baseline: f32,
    pub minor_break: f32,
    pub major_break: f32,
    pub extreme_break: f32,
    pub break_chance_per_hour: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeedDef {
    pub need: Need,
    pub decay: f32,
    pub low: f32,
    pub low_thought: String,
    pub critical: f32,
    pub critical_thought: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GapRow {
    pub min_gap: i32,
    pub mult: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelBalance {
    pub max_level: u32,
    pub xp_base: f32,
    pub xp_growth: f32,
    pub kill_xp_per_level: f32,
    pub boss_xp_mult: f32,
    pub contract_xp_mult: f32,
    pub xp_level_gap: Vec<GapRow>,
    pub training_xp_per_hour: f32,
    pub training_level_cap: u32,
    pub level_up_recognition: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecBalance {
    pub unlock_level: u32,
    pub respec_gold_cost: i64,
    pub trait_tag_weight: f32,
    pub god_tag_weight: f32,
    pub random_weight: f32,
    pub hate_threshold: f32,
}

// ---------------------------------------------------------------------------------------------
// Definitions

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecDef {
    pub id: String,
    pub name: String,
    pub role: Role,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassDef {
    pub id: String,
    pub name: String,
    pub weight: f32,
    pub armor: ArmorType,
    pub base_hp: f32,
    pub hp_per_level: f32,
    pub base_power: f32,
    pub power_per_level: f32,
    pub base_mana: f32,
    pub specs: Vec<SpecDef>,
}

impl ClassDef {
    pub fn spec(&self, id: &str) -> Option<&SpecDef> {
        self.specs.iter().find(|s| s.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraitDef {
    pub id: String,
    pub name: String,
    pub desc: String,
    #[serde(default)]
    pub modifiers: Vec<Modifier>,
    #[serde(default)]
    pub flags: Vec<TraitFlag>,
    #[serde(default)]
    pub spec_affinity: Vec<String>,
    #[serde(default)]
    pub spec_aversion: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThoughtDef {
    pub id: String,
    pub label: String,
    pub mood: f32,
    /// 0 = situational (recomputed each hour), otherwise memory duration in days.
    pub days: f32,
    #[serde(default = "one")]
    pub stack_limit: u32,
    #[serde(default)]
    pub stack_mult: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectDef {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub days: f32,
    #[serde(default)]
    pub modifiers: Vec<Modifier>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NameLists {
    pub first: Vec<String>,
    pub family: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// The database

#[derive(Debug, Clone)]
pub struct ContentDb {
    pub balance: Balance,
    pub classes: BTreeMap<String, ClassDef>,
    pub traits: BTreeMap<String, TraitDef>,
    pub thoughts: BTreeMap<String, ThoughtDef>,
    pub effects: BTreeMap<String, EffectDef>,
    pub gods: BTreeMap<String, GodDef>,
    pub names: NameLists,
}

macro_rules! content_files {
    ($($file:literal),* $(,)?) => {
        /// Files that make up a content set, relative to the data folder.
        pub const CONTENT_FILES: &[&str] = &[$($file),*];

        fn embedded_source(file: &str) -> Option<&'static str> {
            match file {
                $($file => Some(include_str!(concat!("../../../data/", $file))),)*
                _ => None,
            }
        }
    };
}
content_files!("balance.ron", "classes.ron", "traits.ron", "thoughts.ron", "effects.ron", "gods.ron", "names.ron");

trait HasId {
    fn id(&self) -> &str;
}
macro_rules! has_id {
    ($($t:ty),*) => { $(impl HasId for $t { fn id(&self) -> &str { &self.id } })* };
}
has_id!(ClassDef, TraitDef, ThoughtDef, EffectDef, GodDef);

fn parse<T: for<'de> Deserialize<'de>>(file: &str, src: &str) -> Result<T, String> {
    ron::from_str(src).map_err(|e| format!("{file}: {e}"))
}

fn index<T: HasId>(file: &str, items: Vec<T>) -> Result<BTreeMap<String, T>, String> {
    let mut map = BTreeMap::new();
    for item in items {
        let id = item.id().to_string();
        if map.insert(id.clone(), item).is_some() {
            return Err(format!("{file}: duplicate id '{id}'"));
        }
    }
    Ok(map)
}

impl ContentDb {
    /// The content set compiled into the binary from `data/`.
    pub fn builtin() -> ContentDb {
        Self::from_sources(|f| embedded_source(f).map(str::to_string).ok_or_else(|| f.into()))
            .expect("embedded content must load and validate")
    }

    /// Load a content set from a folder containing all of [`CONTENT_FILES`].
    pub fn load_dir(dir: &Path) -> Result<ContentDb, String> {
        Self::from_sources(|f| {
            std::fs::read_to_string(dir.join(f)).map_err(|e| format!("{}: {e}", dir.join(f).display()))
        })
    }

    pub fn from_sources(mut read: impl FnMut(&str) -> Result<String, String>) -> Result<ContentDb, String> {
        let db = ContentDb {
            balance: parse("balance.ron", &read("balance.ron")?)?,
            classes: index("classes.ron", parse("classes.ron", &read("classes.ron")?)?)?,
            traits: index("traits.ron", parse("traits.ron", &read("traits.ron")?)?)?,
            thoughts: index("thoughts.ron", parse("thoughts.ron", &read("thoughts.ron")?)?)?,
            effects: index("effects.ron", parse("effects.ron", &read("effects.ron")?)?)?,
            gods: index("gods.ron", parse("gods.ron", &read("gods.ron")?)?)?,
            names: parse("names.ron", &read("names.ron")?)?,
        };
        db.validate()?;
        Ok(db)
    }

    /// Cross-reference checks: every id the code or other files mention must exist.
    pub fn validate(&self) -> Result<(), String> {
        let mut errs = Vec::new();
        for id in crate::ids::THOUGHTS {
            if !self.thoughts.contains_key(*id) {
                errs.push(format!("code uses thought '{id}', missing from thoughts.ron"));
            }
        }
        for id in crate::ids::EFFECTS {
            if !self.effects.contains_key(*id) {
                errs.push(format!("code uses effect '{id}', missing from effects.ron"));
            }
        }
        for n in &self.balance.needs {
            for t in [&n.low_thought, &n.critical_thought] {
                if !self.thoughts.contains_key(t) {
                    errs.push(format!("balance.needs references unknown thought '{t}'"));
                }
            }
        }
        if self.balance.schedule.len() != 24 {
            errs.push(format!("balance.schedule must have 24 entries, has {}", self.balance.schedule.len()));
        }
        for t in self.traits.values() {
            for c in &t.conflicts {
                if !self.traits.contains_key(c) {
                    errs.push(format!("trait '{}' conflicts with unknown trait '{c}'", t.id));
                }
            }
        }
        for g in self.gods.values() {
            for e in g.blessings.iter().chain(&g.wrath) {
                if !self.effects.contains_key(e) {
                    errs.push(format!("god '{}' references unknown effect '{e}'", g.id));
                }
            }
            if g.blessings.is_empty() || g.wrath.is_empty() {
                errs.push(format!("god '{}' needs at least one blessing and one wrath", g.id));
            }
        }
        for g in self.balance.faith.world_worship.keys() {
            if !self.gods.contains_key(g) {
                errs.push(format!("balance.faith.world_worship names unknown god '{g}'"));
            }
        }
        for c in self.classes.values() {
            if c.specs.is_empty() {
                errs.push(format!("class '{}' has no specs", c.id));
            }
        }
        let gap = &self.balance.levels.xp_level_gap;
        if gap.windows(2).any(|w| w[0].min_gap >= w[1].min_gap) {
            errs.push("balance.levels.xp_level_gap must be sorted by min_gap".into());
        }
        if errs.is_empty() { Ok(()) } else { Err(errs.join("\n")) }
    }

    pub fn thought(&self, id: &str) -> &ThoughtDef {
        &self.thoughts[id]
    }

    pub fn trait_has_flag(&self, trait_id: &str, flag: TraitFlag) -> bool {
        self.traits.get(trait_id).is_some_and(|t| t.flags.contains(&flag))
    }

    pub fn trait_stat(&self, trait_id: &str, stat: Stat) -> f32 {
        self.traits
            .get(trait_id)
            .map(|t| t.modifiers.iter().filter(|m| m.stat == stat).map(|m| m.value).sum())
            .unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_content_loads_and_validates() {
        let db = ContentDb::builtin();
        assert!(db.classes.len() >= 7);
        assert!(db.traits.contains_key("greedy"));
    }

    #[test]
    fn load_dir_matches_builtin() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let db = ContentDb::load_dir(&dir).unwrap();
        assert_eq!(db.classes.len(), ContentDb::builtin().classes.len());
    }

    #[test]
    fn missing_thought_is_reported() {
        let err = ContentDb::from_sources(|f| {
            let s = embedded_source(f).unwrap().to_string();
            Ok(if f == "thoughts.ron" { s.replace("\"tired\"", "\"tyred\"") } else { s })
        })
        .unwrap_err();
        assert!(err.contains("tired"), "{err}");
    }
}
