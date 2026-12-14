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
    /// Wants a window seat at meals.
    WantsWindowSeat,
    /// Prefers to eat alone.
    Loner,
    /// As expedition leader: searches every side passage for loot.
    LootHungry,
    /// As expedition leader: avoids optional fights.
    Cautious,
    /// As expedition leader: picks every fight.
    Reckless,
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
    pub combat: CombatBalance,
    pub loot: LootBalance,
    pub professions: ProfessionBalance,
    pub story: StoryBalance,
    pub hall: HallBalance,
    pub places: PlacesBalance,
    pub delve: DelveBalance,
}

/// Exploring a dungeon map: walking, gathering, and how leaders weigh detours.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DelveBalance {
    /// Party walking speed through passages, meters per second.
    pub walk_speed: f32,
    /// Seconds a gatherer spends on one node.
    pub gather_seconds: f32,
    /// Beat before setting off, so a decision can be read.
    pub pause_seconds: f32,
    /// Gold a leader would trade for one point of expected harm (from a mock fight).
    pub danger_gold: f32,
    /// Judgement noise on expected harm: x in [1 - noise, 1 + noise].
    pub danger_noise: f32,
    /// Greedy leaders value loot this much more.
    pub greed_mult: f32,
    /// Cautious leaders fear harm this much more.
    pub caution_mult: f32,
    /// Expected harm above which a leader tries to sneak past avoidable enemies.
    pub sneak_danger: f32,
    pub sneak_base: f32,
    pub sneak_per_rogue: f32,
    pub sneak_max: f32,
    /// Extra hours away per room visited (on top of professions.expedition_hours).
    pub hours_per_room: f32,
}

/// Where people do things at home: seating at meals, beds, strolls.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacesBalance {
    /// Seat choice: weight of (opinion / 100) per tablemate.
    pub company_weight: f32,
    /// Seat choice: bonus for a window seat, for those who want one.
    pub window_weight: f32,
    /// Seat choice for loners: penalty per tablemate.
    pub loner_crowd_penalty: f32,
    /// Food restored when the seating upset them (eats less).
    pub upset_eat_mult: f32,
    /// Opinion change between tablemates per shared meal.
    pub table_chat_opinion: f32,
    /// Rest restored sleeping on the floor (no free bed).
    pub floor_rest_mult: f32,
    /// Chance a member spends a leisure hour outdoors instead of in the common room.
    pub leisure_outdoor_chance: f32,
    /// Walking pace in hall cells (metres) per in-game minute.
    pub walk_speed: f32,
    /// How long a meal takes, in minutes at the table.
    pub meal_minutes: u32,
    /// At mealtimes, people eat if their food need is below this.
    pub meal_appetite: f32,
    /// Outside sleeping hours, a sleeper gets up once rest reaches this.
    pub wake_rest: f32,
    /// How long a conversation lasts, in minutes.
    pub chat_minutes: u32,
    /// How close (in cells) two free people must be to strike up a conversation.
    pub chat_radius: f32,
    /// Gatherers head back to the storeroom once they carry this many materials.
    pub haul_at: u32,
    /// Minutes spent putting a haul away.
    pub haul_minutes: u32,
    /// Minutes at one chore before moving to the next.
    pub chore_minutes: u32,
    /// Minutes before a strolling member picks a new spot to wander to.
    pub stroll_minutes: u32,
    /// Free time: how much the hour's scheduled activity counts in picking what to do
    /// (added to the need deficit of praying / socializing / relaxing).
    pub schedule_nudge: f32,
    /// Free time: minutes someone stays with a pastime before switching once its need is met.
    pub free_min_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HallBalance {
    pub missing_room_mult: f32,
    pub expected_wage_per_level: f32,
    pub starting_wage: i64,
    pub starting_stock: Vec<(String, u32)>,
    pub underpaid_ratio: f32,
    pub paid_well_ratio: f32,
    pub default_packing: Vec<(String, u32)>,
    pub alert_cooldown_days: i64,
    pub bandage_death_mult: f32,
    pub repair_kit_points: f32,
    pub repair_kit_threshold: f32,
    pub demolish_refund: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SupplyKind {
    Food,
    Flask,
    Bandage,
    RepairKit,
}

fn one_f() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomTier {
    pub name: String,
    #[serde(default)]
    pub cost: i64,
    #[serde(default)]
    pub materials: Vec<(String, u32)>,
    pub restore_mult: f32,
    #[serde(default)]
    pub quality_ceiling: Option<Quality>,
    #[serde(default)]
    pub capacity: u32,
    #[serde(default = "one_f")]
    pub spoil_mult: f32,
    #[serde(default)]
    pub thought: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomDef {
    pub id: String,
    pub name: String,
    pub size: (i32, i32),
    #[serde(default)]
    pub activities: Vec<Activity>,
    #[serde(default)]
    pub stations: Vec<String>,
    pub build_cost: i64,
    #[serde(default)]
    pub build_materials: Vec<(String, u32)>,
    pub tiers: Vec<RoomTier>,
    /// What stands in the room. Beds, seats, benches and stations are where people do things.
    #[serde(default)]
    pub furniture: Vec<FurnitureDef>,
}

/// Furniture kinds. Each kind has a fixed footprint and fixed spots (see `places.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FurnitureKind {
    Bed,
    Table,
    Bench,
    Altar,
    Anvil,
    Workbench,
    Stove,
    Cauldron,
    Dummy,
    Hearth,
    Crib,
    Crate,
    Shelf,
}

/// A row of furniture in a room: `count` pieces starting at `at` (cells from the room's
/// corner), each `step` further along.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FurnitureDef {
    pub kind: FurnitureKind,
    pub at: (f32, f32),
    #[serde(default = "one")]
    pub count: u32,
    #[serde(default)]
    pub step: (f32, f32),
    /// Professions worked here (stations).
    #[serde(default)]
    pub professions: Vec<String>,
}

/// A gathering site in the wilds around the hall (grid coordinates, outside the plot).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WildSite {
    pub node: String,
    pub name: String,
    pub pos: (f32, f32),
    /// What working it looks like ("Hunting", "Fishing").
    pub verb: String,
    /// Successful harvests per day before the site is picked clean.
    pub daily: u32,
}

/// rooms.ron: a mod may override the grid or starting layout, and add/override room kinds.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoomsFile {
    #[serde(default)]
    pub grid: Option<(i32, i32)>,
    /// Width of the doorway in the middle of each wall, in cells.
    #[serde(default)]
    pub door: Option<f32>,
    #[serde(default)]
    pub start: Option<Vec<(String, i32, i32)>>,
    #[serde(default)]
    pub rooms: Vec<RoomDef>,
    #[serde(default)]
    pub wilds: Option<Vec<WildSite>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct NamesFile {
    #[serde(default)]
    first: Vec<String>,
    #[serde(default)]
    family: Vec<String>,
}

/// Optional `mod.ron` in a mod folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModManifest {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
}

/// One layer of content: the base game or a mod, with the source text of the files it has.
#[derive(Debug, Clone)]
pub struct Layer {
    pub name: String,
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoryBalance {
    pub understaffed_applicant_mult: f32,
    pub guild_target_size: usize,
    pub max_guild_size: usize,
    pub applicant_relative_chance: f32,
    pub recent_loss_days: i64,
    pub caravan_sell_fraction: f32,
    pub caravan_buys: Vec<(String, u32, i64)>,
    pub festival_mood: f32,
    pub plague_victims: (u32, u32),
    pub fire_stock_loss: f32,
    pub theft_gold_fraction: f32,
    pub shortage_loss: f32,
    pub poach_base_chance: f32,
    pub prophet_convert_chance: f32,
    pub incursion_enemies: Vec<String>,
    pub world_boss_level: u32,
    pub rival_boss_margin: f32,
    pub rival_attempt_chance: f32,
    pub sulk_hours: u64,
    pub break_cooldown_days: i64,
    pub extreme_defect_chance: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EventCategory {
    World,
    Divine,
    Social,
    Economic,
    Home,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    Applicant,
    Proposal,
    Feud,
    Poach,
    Festival,
    Plague,
    WorldBoss,
    Prophet,
    Miracle,
    Caravan,
    Shortage,
    PriceCrash,
    Fire,
    Theft,
    Incursion,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventDef {
    pub id: String,
    pub name: String,
    pub category: EventCategory,
    pub kind: EventKind,
    pub cost: f32,
    pub weight: f32,
    pub cooldown_days: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorytellerDef {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub gap_days: (i64, i64),
    pub threat_base: f32,
    pub threat_per_day: f32,
    pub wealth_weight: f32,
    pub randomness: f32,
    pub loss_relief: f32,
    pub major_cost: f32,
    pub calm_days: i64,
    pub weights: BTreeMap<EventCategory, f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RivalDef {
    pub id: String,
    pub name: String,
    pub patron: String,
    pub members: u32,
    pub strength: f32,
    pub growth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Passion {
    Averse,
    None,
    Interested,
    Burning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OddsRow {
    pub max_gap: i32,
    pub success: f32,
    pub crit_fail: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QualityRow {
    pub min_margin: i32,
    pub weights: BTreeMap<Quality, f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfessionBalance {
    pub odds: Vec<OddsRow>,
    pub xp_per_attempt: f32,
    pub xp_level_gap: Vec<GapRow>,
    pub xp_base: f32,
    pub xp_growth: f32,
    pub failure_xp_mult: f32,
    pub passion_xp: BTreeMap<Passion, f32>,
    pub quality_by_margin: Vec<QualityRow>,
    pub craft_quality_margin: f32,
    pub yield_per_margin: f32,
    pub rare_per_margin: f32,
    pub gather_hours: f32,
    pub gather_injury_chance: f32,
    pub risky_injury_chance: f32,
    pub repair_points_per_hour: f32,
    pub medicine_death_reduction: f32,
    pub medicine_heal_bonus: f32,
    pub expedition_hours: u64,
    pub min_order_success: f32,
    pub specialist_level: u32,
    pub starting_specialists: Vec<(String, (u32, u32), Passion)>,
    pub trained_professions: (u32, u32),
    pub trained_level: (u32, u32),
    pub passion_chances: BTreeMap<Passion, f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfKind {
    Gathering,
    Crafting,
    Service,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerkDef {
    pub level: u32,
    pub name: String,
    pub mods: Vec<Modifier>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfessionDef {
    pub id: String,
    pub name: String,
    pub kind: ProfKind,
    #[serde(default)]
    pub risky: bool,
    #[serde(default)]
    pub perks: Vec<PerkDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialDef {
    pub id: String,
    pub name: String,
    pub value: i64,
    #[serde(default)]
    pub effect: Option<String>,
    #[serde(default)]
    pub spoil_per_day: f32,
    #[serde(default)]
    pub supply: Option<SupplyKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeDef {
    pub id: String,
    pub name: String,
    pub profession: String,
    pub level: u32,
    pub material: String,
    #[serde(rename = "yield")]
    pub yield_range: (u32, u32),
    #[serde(default)]
    pub rare: Option<(String, f32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RecipeOutput {
    Item(String),
    Material(String, u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipeDef {
    pub id: String,
    pub name: String,
    pub profession: String,
    pub level: u32,
    pub hours: f32,
    pub inputs: Vec<(String, u32)>,
    pub output: RecipeOutput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Slot {
    MainHand,
    OffHand,
    Head,
    Body,
    Trinket,
    Relic,
}

impl Slot {
    pub const ALL: [Slot; 6] = [Slot::MainHand, Slot::OffHand, Slot::Head, Slot::Body, Slot::Trinket, Slot::Relic];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Quality {
    Crude,
    Common,
    Fine,
    Masterwork,
    Legendary,
}

impl Quality {
    pub const ALL: [Quality; 5] =
        [Quality::Crude, Quality::Common, Quality::Fine, Quality::Masterwork, Quality::Legendary];
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LootBalance {
    pub quality_weights: BTreeMap<Quality, f32>,
    pub quality_mult: BTreeMap<Quality, f32>,
    pub affixes_by_quality: BTreeMap<Quality, usize>,
    pub luck_shift: f32,
    pub max_durability: f32,
    pub durability_per_fight: f32,
    pub durability_on_down: f32,
    pub repair_gold_per_point: f32,
    pub score_power: f32,
    pub score_armor: f32,
    pub score_affix: f32,
    pub favoritism_margin: u32,
    pub council_size: usize,
    pub council_bias: f32,
    pub dkp_per_run: i32,
    pub dkp_item_cost: i32,
    pub dkp_newcomer_days: i64,
    pub ninja_mood_max: f32,
    pub ninja_chance: f32,
    pub starting_quality: Quality,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub slot: Slot,
    pub level: u32,
    #[serde(default)]
    pub power: f32,
    #[serde(default)]
    pub armor: f32,
    #[serde(default)]
    pub armor_type: Option<ArmorType>,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub mods: Vec<Modifier>,
    #[serde(default)]
    pub set: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AffixDef {
    pub id: String,
    pub name: String,
    pub weight: f32,
    pub mods: Vec<Modifier>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetDef {
    pub id: String,
    pub name: String,
    pub pieces: usize,
    pub mods: Vec<Modifier>,
}

/// items.ron: every list optional so a mod can provide just the entries it adds or overrides.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ItemsFile {
    #[serde(default)]
    items: Vec<ItemDef>,
    #[serde(default)]
    affixes: Vec<AffixDef>,
    #[serde(default)]
    sets: Vec<SetDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatBalance {
    pub dt: f32,
    pub gcd: f32,
    pub move_speed: f32,
    pub armor_k: f32,
    pub armor_by_type: BTreeMap<ArmorType, f32>,
    pub tank_armor_bonus: f32,
    pub tank_hp_bonus: f32,
    pub crit_base: f32,
    pub crit_mult: f32,
    pub mana_regen_frac: f32,
    pub base_mistake: f32,
    pub mood_mistake_weight: f32,
    pub cohesion_weight: f32,
    pub snowball_weight: f32,
    pub base_reaction: f32,
    pub opener_threat: f32,
    pub taunt_threat_bonus: f32,
    pub enrage_mult: f32,
    pub time_limit: f32,
    pub pull_early_chance: f32,
    pub early_pull_delay: f32,
    pub early_pull_threat_mult: f32,
    pub cover_snowball_relief: f32,
    pub mistake_stand_time: f32,
    pub blame_opinion: f32,
    pub cover_opinion: f32,
    pub rage_quit_opinion: f32,
    pub rage_quit_chance: f32,
    pub death_chance_on_down: f32,
    pub wipe_death_chance: f32,
    pub injury_chance_on_down: f32,
    pub vendetta_damage: f32,
    pub bond_opinion: f32,
    pub duo_runs_for_synergy: u32,
    pub duo_synergy: f32,
    pub victory_recognition: f32,
    pub boss_recognition: f32,
    pub wipe_repair_gold: i64,
    pub party_spacing: f32,
    pub arena_half_width: f32,
}

// ---------------------------------------------------------------------------------------------
// Combat content

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityKind {
    Damage,
    Heal,
    Taunt,
    Interrupt,
    Shield,
    Buff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetRule {
    Enemy,
    LowestAlly,
    SelfOnly,
    AllAllies,
    AllEnemies,
}

fn default_threat() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbilityDef {
    pub id: String,
    pub name: String,
    pub class: String,
    #[serde(default)]
    pub spec: Option<String>,
    pub kind: AbilityKind,
    pub target: TargetRule,
    #[serde(default)]
    pub domain: Option<crate::stats::Domain>,
    #[serde(default)]
    pub power: f32,
    #[serde(default)]
    pub cooldown: f32,
    #[serde(default)]
    pub mana: f32,
    #[serde(default)]
    pub range: f32,
    #[serde(default = "default_threat")]
    pub threat: f32,
    #[serde(default)]
    pub unlock: u32,
    #[serde(default)]
    pub major: bool,
    #[serde(default)]
    pub buff: Option<Modifier>,
    #[serde(default)]
    pub duration: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Condition {
    Always,
    AllyHpBelow(f32),
    SelfHpBelow(f32),
    PartyHpBelow(f32),
    EnemyCasting,
    TargetNotOnTank,
    BossHpBelow(f32),
    TimeAfter(f32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gambit {
    pub when: Condition,
    #[serde(rename = "use")]
    pub ability: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BossAbilityKind {
    Cleave(f32),
    GroundPool(f32, f32, f32),
    RaidWide,
    Cast(f32),
    Summon(String, u32),
    Enrage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BossAbilityDef {
    pub id: String,
    pub name: String,
    pub kind: BossAbilityKind,
    pub damage: f32,
    pub first_at: f32,
    pub every: f32,
    #[serde(default)]
    pub domain: Option<crate::stats::Domain>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyDef {
    pub id: String,
    pub name: String,
    pub level: u32,
    pub hp: f32,
    pub damage: f32,
    pub swing: f32,
    pub range: f32,
    pub domain: crate::stats::Domain,
    pub armor: f32,
    #[serde(default)]
    pub undead: bool,
    #[serde(default)]
    pub boss: bool,
    #[serde(default)]
    pub abilities: Vec<BossAbilityDef>,
    #[serde(default)]
    pub loot: Vec<(String, f32)>,
    #[serde(default)]
    pub drops: u32,
    #[serde(default)]
    pub gold: (i64, i64),
    /// How it looks (presentation only).
    #[serde(default)]
    pub look: Option<Look>,
}

/// A model to draw something with: a model name (KayKit character or a custom model),
/// a size multiplier and an optional color tint. Presentation only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub model: String,
    #[serde(default = "one_f")]
    pub scale: f32,
    #[serde(default)]
    pub tint: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DungeonKind {
    Grind,
    Dungeon,
    Raid,
}

fn default_room_size() -> (f32, f32) {
    (24.0, 16.0)
}

/// A room of a dungeon map, in meters. Passages (`links`) join rooms both ways.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DungeonRoomDef {
    pub id: String,
    pub name: String,
    /// Center of the room on the dungeon map.
    pub pos: (f32, f32),
    #[serde(default = "default_room_size")]
    pub size: (f32, f32),
    #[serde(default)]
    pub links: Vec<String>,
    #[serde(default)]
    pub enemies: Vec<String>,
    /// The party may try to sneak past these enemies instead of fighting.
    #[serde(default)]
    pub avoidable: bool,
    /// Gathering nodes in the room.
    #[serde(default)]
    pub nodes: Vec<String>,
    /// A cache of gold (min, max); (0, 0) = none.
    #[serde(default)]
    pub gold: (i64, i64),
    /// What the party sees from the doorway, shown when they weigh the detour.
    #[serde(default)]
    pub hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DungeonDef {
    pub id: String,
    pub name: String,
    pub kind: DungeonKind,
    pub level: u32,
    pub party: (usize, usize),
    pub desc: String,
    /// The map. The first room is the entrance; the room with a boss is the goal (else the last).
    pub rooms: Vec<DungeonRoomDef>,
}

impl DungeonDef {
    pub fn room_index(&self, id: &str) -> Option<usize> {
        self.rooms.iter().position(|r| r.id == id)
    }

    /// Rooms joined to room `i` by a passage (links count both ways), in data order.
    pub fn neighbors(&self, i: usize) -> Vec<usize> {
        let id = &self.rooms[i].id;
        (0..self.rooms.len())
            .filter(|&j| {
                j != i && (self.rooms[i].links.contains(&self.rooms[j].id) || self.rooms[j].links.contains(id))
            })
            .collect()
    }

    pub fn goal(&self, enemies: &BTreeMap<String, EnemyDef>) -> usize {
        self.rooms
            .iter()
            .position(|r| r.enemies.iter().any(|e| enemies.get(e).is_some_and(|d| d.boss)))
            .unwrap_or(self.rooms.len().saturating_sub(1))
    }

    /// Shortest route from the entrance to the goal (room indices).
    pub fn main_path(&self, enemies: &BTreeMap<String, EnemyDef>) -> Vec<usize> {
        let goal = self.goal(enemies);
        let mut prev = vec![usize::MAX; self.rooms.len()];
        let mut queue = std::collections::VecDeque::from([0usize]);
        prev[0] = 0;
        while let Some(i) = queue.pop_front() {
            for j in self.neighbors(i) {
                if prev[j] == usize::MAX {
                    prev[j] = i;
                    queue.push_back(j);
                }
            }
        }
        let mut path = vec![goal];
        while *path.last().unwrap() != 0 && prev[*path.last().unwrap()] != usize::MAX {
            let p = prev[*path.last().unwrap()];
            path.push(p);
        }
        path.reverse();
        path
    }

    /// Every gathering node as (room index, node id), flattened; the position in this list
    /// keys destroyed nodes.
    pub fn node_slots(&self) -> Vec<(usize, String)> {
        self.rooms.iter().enumerate().flat_map(|(i, r)| r.nodes.iter().map(move |n| (i, n.clone()))).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BodyRegion {
    Head,
    Torso,
    Arms,
    Legs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InjuryDef {
    pub id: String,
    pub name: String,
    pub region: BodyRegion,
    pub heal_days: (u32, u32),
    pub severe: bool,
    #[serde(default)]
    pub modifiers: Vec<Modifier>,
    #[serde(default)]
    pub scar_chance: f32,
    #[serde(default)]
    pub scar_modifiers: Vec<Modifier>,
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
    pub starting_sibling_pairs: usize,
    pub funeral_grief_mult: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarBalance {
    pub days_per_season: u32,
    pub seasons: Vec<String>,
    pub raid_week_days: u32,
    pub start_year: u32,
    /// Hour of day a new game starts at.
    #[serde(default)]
    pub start_hour: u64,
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
    #[serde(default)]
    pub gambits: Vec<Gambit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassDef {
    pub id: String,
    pub name: String,
    pub weight: f32,
    pub armor: ArmorType,
    pub default_gambits: Vec<Gambit>,
    pub base_hp: f32,
    pub hp_per_level: f32,
    pub base_power: f32,
    pub power_per_level: f32,
    pub base_mana: f32,
    pub mana_per_level: f32,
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
    pub abilities: BTreeMap<String, AbilityDef>,
    pub enemies: BTreeMap<String, EnemyDef>,
    pub dungeons: BTreeMap<String, DungeonDef>,
    pub injuries: BTreeMap<String, InjuryDef>,
    pub items: BTreeMap<String, ItemDef>,
    pub affixes: BTreeMap<String, AffixDef>,
    pub sets: BTreeMap<String, SetDef>,
    pub professions: BTreeMap<String, ProfessionDef>,
    pub materials: BTreeMap<String, MaterialDef>,
    pub nodes: BTreeMap<String, NodeDef>,
    pub recipes: BTreeMap<String, RecipeDef>,
    pub storytellers: BTreeMap<String, StorytellerDef>,
    pub events: BTreeMap<String, EventDef>,
    pub rivals: BTreeMap<String, RivalDef>,
    pub rooms: BTreeMap<String, RoomDef>,
    pub hall_grid: (i32, i32),
    /// Doorway width in the middle of each room wall.
    pub hall_door: f32,
    pub hall_start: Vec<(String, i32, i32)>,
    pub wilds: Vec<WildSite>,
    pub names: NameLists,
    /// Mods layered over the base game, in load order ("name version").
    pub mods: Vec<String>,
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
content_files!(
    "balance.ron",
    "classes.ron",
    "traits.ron",
    "thoughts.ron",
    "effects.ron",
    "gods.ron",
    "abilities.ron",
    "enemies.ron",
    "dungeons.ron",
    "injuries.ron",
    "items.ron",
    "professions.ron",
    "materials.ron",
    "nodes.ron",
    "recipes.ron",
    "storytellers.ron",
    "events.ron",
    "rivals.ron",
    "rooms.ron",
    "names.ron"
);

trait HasId {
    fn id(&self) -> &str;
}
macro_rules! has_id {
    ($($t:ty),*) => { $(impl HasId for $t { fn id(&self) -> &str { &self.id } })* };
}
has_id!(
    ClassDef,
    TraitDef,
    ThoughtDef,
    EffectDef,
    GodDef,
    AbilityDef,
    EnemyDef,
    DungeonDef,
    InjuryDef,
    ItemDef,
    AffixDef,
    SetDef,
    ProfessionDef,
    MaterialDef,
    NodeDef,
    RecipeDef,
    StorytellerDef,
    EventDef,
    RivalDef,
    RoomDef
);

fn parse<T: for<'de> Deserialize<'de>>(file: &str, src: &str) -> Result<T, String> {
    // IMPLICIT_SOME lets data files write `domain: Fire` instead of `domain: Some(Fire)`.
    ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
        .from_str(src)
        .map_err(|e| format!("{file}: {e}"))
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

/// Merge a list file across layers: later layers override entries with the same id and add new ones.
fn merged<T: HasId + for<'de> Deserialize<'de>>(layers: &[Layer], file: &str) -> Result<BTreeMap<String, T>, String> {
    let mut map = BTreeMap::new();
    for l in layers {
        if let Some(src) = l.files.get(file) {
            let label = format!("{}/{file}", l.name);
            for (id, item) in index(&label, parse::<Vec<T>>(&label, src)?)? {
                map.insert(id, item);
            }
        }
    }
    Ok(map)
}

fn by_id<T: HasId>(items: Vec<T>, map: &mut BTreeMap<String, T>) {
    for it in items {
        map.insert(it.id().to_string(), it);
    }
}

impl ContentDb {
    /// The content set compiled into the binary from `data/`.
    pub fn builtin() -> ContentDb {
        Self::from_layers(&[Self::builtin_layer()]).expect("embedded content must load and validate")
    }

    pub fn builtin_layer() -> Layer {
        Layer {
            name: "base".into(),
            files: CONTENT_FILES
                .iter()
                .filter_map(|f| embedded_source(f).map(|s| (f.to_string(), s.to_string())))
                .collect(),
        }
    }

    /// Read whichever content files a folder has (a mod needs only the files it changes).
    pub fn dir_layer(dir: &Path) -> Result<Layer, String> {
        let manifest = std::fs::read_to_string(dir.join("mod.ron")).ok();
        let name = match manifest {
            Some(src) => {
                let m: ModManifest = parse(&format!("{}/mod.ron", dir.display()), &src)?;
                if m.version.is_empty() { m.name } else { format!("{} {}", m.name, m.version) }
            }
            None => dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "mod".into()),
        };
        let mut files = BTreeMap::new();
        for f in CONTENT_FILES {
            let path = dir.join(f);
            if path.exists() {
                files.insert(
                    f.to_string(),
                    std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
                );
            }
        }
        Ok(Layer { name, files })
    }

    /// Load a complete content set from a folder containing all of [`CONTENT_FILES`].
    pub fn load_dir(dir: &Path) -> Result<ContentDb, String> {
        let layer = Self::dir_layer(dir)?;
        if let Some(missing) = CONTENT_FILES.iter().find(|f| !layer.files.contains_key(**f)) {
            return Err(format!("{}: missing {missing}", dir.display()));
        }
        Self::from_layers(&[Layer { name: "base".into(), ..layer }])
    }

    /// The base game plus mod folders, applied in the given order.
    pub fn with_mods(mod_dirs: &[std::path::PathBuf]) -> Result<ContentDb, String> {
        let mut layers = vec![Self::builtin_layer()];
        for d in mod_dirs {
            layers.push(Self::dir_layer(d)?);
        }
        Self::from_layers(&layers)
    }

    /// Every subfolder of `dir`, in name order (missing folder = no mods).
    pub fn mod_dirs_in(dir: &Path) -> Vec<std::path::PathBuf> {
        let mut out: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
            .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect())
            .unwrap_or_default();
        out.sort();
        out
    }

    /// Build a full single-layer content set from a file reader (tests, tools).
    pub fn from_sources(mut read: impl FnMut(&str) -> Result<String, String>) -> Result<ContentDb, String> {
        let mut files = BTreeMap::new();
        for f in CONTENT_FILES {
            files.insert(f.to_string(), read(f)?);
        }
        Self::from_layers(&[Layer { name: "base".into(), files }])
    }

    pub fn from_layers(layers: &[Layer]) -> Result<ContentDb, String> {
        if layers.is_empty() {
            return Err("no content layers".into());
        }
        let last = |file: &str| layers.iter().rev().find_map(|l| l.files.get(file).map(|s| (l, s)));
        let (bl, bsrc) = last("balance.ron").ok_or("no balance.ron")?;
        let balance: Balance = parse(&format!("{}/balance.ron", bl.name), bsrc)?;
        let (mut items, mut affixes, mut sets) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let (mut rooms, mut grid, mut start, mut wilds, mut door) = (BTreeMap::new(), None, None, None, None);
        let mut names = NameLists { first: Vec::new(), family: Vec::new() };
        for l in layers {
            if let Some(src) = l.files.get("items.ron") {
                let f: ItemsFile = parse(&format!("{}/items.ron", l.name), src)?;
                by_id(f.items, &mut items);
                by_id(f.affixes, &mut affixes);
                by_id(f.sets, &mut sets);
            }
            if let Some(src) = l.files.get("rooms.ron") {
                let f: RoomsFile = parse(&format!("{}/rooms.ron", l.name), src)?;
                grid = f.grid.or(grid);
                door = f.door.or(door);
                start = f.start.or(start);
                wilds = f.wilds.or(wilds);
                by_id(f.rooms, &mut rooms);
            }
            if let Some(src) = l.files.get("names.ron") {
                let f: NamesFile = parse(&format!("{}/names.ron", l.name), src)?;
                for n in f.first {
                    if !names.first.contains(&n) {
                        names.first.push(n);
                    }
                }
                for n in f.family {
                    if !names.family.contains(&n) {
                        names.family.push(n);
                    }
                }
            }
        }
        let db = ContentDb {
            hall_grid: grid.ok_or("rooms.ron: no grid")?,
            hall_door: door.ok_or("rooms.ron: no door width")?,
            hall_start: start.ok_or("rooms.ron: no start layout")?,
            wilds: wilds.unwrap_or_default(),
            rooms,
            items,
            affixes,
            sets,
            balance,
            classes: merged(layers, "classes.ron")?,
            traits: merged(layers, "traits.ron")?,
            thoughts: merged(layers, "thoughts.ron")?,
            effects: merged(layers, "effects.ron")?,
            gods: merged(layers, "gods.ron")?,
            abilities: merged(layers, "abilities.ron")?,
            enemies: merged(layers, "enemies.ron")?,
            dungeons: merged(layers, "dungeons.ron")?,
            injuries: merged(layers, "injuries.ron")?,
            professions: merged(layers, "professions.ron")?,
            materials: merged(layers, "materials.ron")?,
            nodes: merged(layers, "nodes.ron")?,
            recipes: merged(layers, "recipes.ron")?,
            storytellers: merged(layers, "storytellers.ron")?,
            events: merged(layers, "events.ron")?,
            rivals: merged(layers, "rivals.ron")?,
            names,
            mods: layers.iter().skip(1).map(|l| l.name.clone()).collect(),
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
            let gambits = c
                .default_gambits
                .iter()
                .map(|g| (None, g))
                .chain(c.specs.iter().flat_map(|s| s.gambits.iter().map(move |g| (Some(&s.id), g))));
            for (spec, g) in gambits {
                match self.abilities.get(&g.ability) {
                    None => errs.push(format!("class '{}' gambit uses unknown ability '{}'", c.id, g.ability)),
                    Some(a) if a.class != c.id || (a.spec.is_some() && a.spec.as_ref() != spec) => {
                        errs.push(format!("class '{}' spec {spec:?} cannot use ability '{}'", c.id, g.ability))
                    }
                    _ => {}
                }
            }
        }
        for a in self.abilities.values() {
            if !self.classes.contains_key(&a.class) {
                errs.push(format!("ability '{}' has unknown class '{}'", a.id, a.class));
            }
        }
        for e in self.enemies.values() {
            for ab in &e.abilities {
                if let BossAbilityKind::Summon(add, _) = &ab.kind
                    && !self.enemies.contains_key(add)
                {
                    errs.push(format!("enemy '{}' summons unknown enemy '{add}'", e.id));
                }
            }
        }
        for e in self.enemies.values() {
            for (item, _) in &e.loot {
                if !self.items.contains_key(item) {
                    errs.push(format!("enemy '{}' drops unknown item '{item}'", e.id));
                }
            }
        }
        for i in self.items.values() {
            if let Some(s) = &i.set
                && !self.sets.contains_key(s)
            {
                errs.push(format!("item '{}' is in unknown set '{s}'", i.id));
            }
            for c in &i.classes {
                if !self.classes.contains_key(c) {
                    errs.push(format!("item '{}' names unknown class '{c}'", i.id));
                }
            }
        }
        for n in self.nodes.values() {
            if !self.professions.contains_key(&n.profession) {
                errs.push(format!("node '{}' uses unknown profession '{}'", n.id, n.profession));
            }
            let rare = n.rare.as_ref().map(|r| &r.0);
            for m in std::iter::once(&n.material).chain(rare) {
                if !self.materials.contains_key(m) {
                    errs.push(format!("node '{}' yields unknown material '{m}'", n.id));
                }
            }
        }
        for r in self.recipes.values() {
            if !self.professions.contains_key(&r.profession) {
                errs.push(format!("recipe '{}' uses unknown profession '{}'", r.id, r.profession));
            }
            for (m, _) in &r.inputs {
                if !self.materials.contains_key(m) {
                    errs.push(format!("recipe '{}' needs unknown material '{m}'", r.id));
                }
            }
            match &r.output {
                RecipeOutput::Item(i) if !self.items.contains_key(i) => {
                    errs.push(format!("recipe '{}' makes unknown item '{i}'", r.id))
                }
                RecipeOutput::Material(m, _) if !self.materials.contains_key(m) => {
                    errs.push(format!("recipe '{}' makes unknown material '{m}'", r.id))
                }
                _ => {}
            }
        }
        for (p, _, _) in &self.balance.professions.starting_specialists {
            if !self.professions.contains_key(p) {
                errs.push(format!("balance.professions.starting_specialists: unknown profession '{p}'"));
            }
        }
        for r in self.rivals.values() {
            if !self.gods.contains_key(&r.patron) {
                errs.push(format!("rival '{}' has unknown patron '{}'", r.id, r.patron));
            }
        }
        for e in &self.balance.story.incursion_enemies {
            if !self.enemies.contains_key(e) {
                errs.push(format!("balance.story.incursion_enemies: unknown enemy '{e}'"));
            }
        }
        for (m, _, _) in &self.balance.story.caravan_buys {
            if !self.materials.contains_key(m) {
                errs.push(format!("balance.story.caravan_buys: unknown material '{m}'"));
            }
        }
        for r in self.rooms.values() {
            if r.tiers.is_empty() {
                errs.push(format!("room '{}' has no tiers", r.id));
            }
            for st in &r.stations {
                if !self.professions.contains_key(st) {
                    errs.push(format!("room '{}' has unknown station profession '{st}'", r.id));
                }
            }
            let mats = r.build_materials.iter().chain(r.tiers.iter().flat_map(|t| &t.materials));
            for (m, _) in mats {
                if !self.materials.contains_key(m) {
                    errs.push(format!("room '{}' needs unknown material '{m}'", r.id));
                }
            }
            for t in r.tiers.iter().filter_map(|t| t.thought.as_ref()) {
                if !self.thoughts.contains_key(t) {
                    errs.push(format!("room '{}' uses unknown thought '{t}'", r.id));
                }
            }
        }
        for r in self.rooms.values() {
            for p in r.furniture.iter().flat_map(|f| &f.professions) {
                if !self.professions.contains_key(p) {
                    errs.push(format!("room '{}' furniture uses unknown profession '{p}'", r.id));
                }
            }
        }
        for w in &self.wilds {
            if !self.nodes.contains_key(&w.node) {
                errs.push(format!("rooms.ron wilds uses unknown node '{}'", w.node));
            }
        }
        for (k, _, _) in &self.hall_start {
            if !self.rooms.contains_key(k) {
                errs.push(format!("rooms.ron start uses unknown room '{k}'"));
            }
        }
        for m in self.materials.values() {
            if let Some(e) = &m.effect
                && !self.effects.contains_key(e)
            {
                errs.push(format!("material '{}' has unknown effect '{e}'", m.id));
            }
        }
        for (m, _) in &self.balance.hall.starting_stock {
            if !self.materials.contains_key(m) {
                errs.push(format!("balance.hall.starting_stock: unknown material '{m}'"));
            }
        }
        for (m, _) in &self.balance.hall.default_packing {
            if self.materials.get(m).and_then(|d| d.supply).is_none() {
                errs.push(format!("balance.hall.default_packing: '{m}' is not a supply"));
            }
        }
        if self.names.first.is_empty() || self.names.family.is_empty() {
            errs.push("names.ron needs first and family names".into());
        }
        if self.storytellers.is_empty() {
            errs.push("storytellers.ron is empty".into());
        }
        for d in self.dungeons.values() {
            if d.rooms.is_empty() {
                errs.push(format!("dungeon '{}' has no rooms", d.id));
                continue;
            }
            for r in &d.rooms {
                for n in &r.nodes {
                    if !self.nodes.contains_key(n) {
                        errs.push(format!("dungeon '{}' room '{}' has unknown node '{n}'", d.id, r.id));
                    }
                }
                for e in &r.enemies {
                    if !self.enemies.contains_key(e) {
                        errs.push(format!("dungeon '{}' room '{}' has unknown enemy '{e}'", d.id, r.id));
                    }
                }
                for l in &r.links {
                    if d.room_index(l).is_none() {
                        errs.push(format!("dungeon '{}' room '{}' links to unknown room '{l}'", d.id, r.id));
                    }
                }
            }
            let path = d.main_path(&self.enemies);
            if path.first() != Some(&0) {
                errs.push(format!("dungeon '{}': no passage from the entrance to the goal", d.id));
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
    fn mods_override_and_add_by_id() {
        let mut files = BTreeMap::new();
        files.insert(
            "enemies.ron".to_string(),
            r#"[(id: "ashmaw", name: "Ashmaw the Lesser", level: 20, hp: 1000.0, damage: 10.0, swing: 2.0, range: 3.0, domain: Fire, armor: 0.0, boss: true)]"#
                .to_string(),
        );
        files.insert(
            "traits.ron".to_string(),
            r#"[(id: "iron_stomach", name: "Iron stomach", desc: "Eats anything.")]"#.to_string(),
        );
        let db =
            ContentDb::from_layers(&[ContentDb::builtin_layer(), Layer { name: "test_mod".into(), files }]).unwrap();
        assert_eq!(db.enemies["ashmaw"].hp, 1000.0, "override by id");
        assert!(db.traits.contains_key("iron_stomach"), "new id added");
        assert!(db.traits.contains_key("greedy"), "base entries kept");
        assert_eq!(db.mods, vec!["test_mod".to_string()]);
    }

    #[test]
    fn broken_mod_reference_is_rejected() {
        let mut files = BTreeMap::new();
        files.insert("dungeons.ron".to_string(), r#"[(id: "x", name: "X", kind: Dungeon, level: 1, party: (1, 5), desc: "", rooms: [(id: "a", name: "A", pos: (0.0, 0.0), enemies: ["nobody"])])]"#.to_string());
        let err =
            ContentDb::from_layers(&[ContentDb::builtin_layer(), Layer { name: "bad".into(), files }]).unwrap_err();
        assert!(err.contains("nobody"), "{err}");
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
