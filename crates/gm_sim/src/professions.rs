//! Professions: skill levels and passions, level-gap odds and critical failures, gathering,
//! crafting with quality from margin, mastery perks, signed work, work orders, medicine.

use serde::{Deserialize, Serialize};

use crate::character::{CharId, Character};
use crate::content::{ContentDb, Deed, Passion, ProfKind, Quality, RecipeOutput};
use crate::ids::thought as th;
use crate::items::{self, ItemId};
use crate::stats::{self, Stat};
use crate::world::{LogCategory, World};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProfSkill {
    pub level: u32,
    pub xp: f32,
    pub passion: Passion,
}

impl Default for ProfSkill {
    fn default() -> Self {
        ProfSkill { level: 1, xp: 0.0, passion: Passion::None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OrderTarget {
    /// Make this many, then stop.
    Count(u32),
    /// Keep the stockpile (or vault) at this many.
    UntilStock(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkOrder {
    pub recipe: String,
    pub target: OrderTarget,
    pub done: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Attempt {
    Success,
    Failure,
    CritFail,
}

pub fn skill(c: &Character, prof: &str) -> ProfSkill {
    c.professions.get(prof).copied().unwrap_or_default()
}

/// A stat while doing a given profession: global modifiers plus that profession's perks.
pub fn prof_stat(world: &World, content: &ContentDb, who: CharId, prof: &str, stat: Stat) -> f32 {
    let level = skill(&world.chars[who], prof).level;
    let perks = content.professions[prof].perks.iter().filter(|p| level >= p.level).flat_map(|p| &p.mods);
    world.stat(content, who, stat, None) + stats::sum(perks, stat, None)
}

/// (success, crit_fail) chances for gap = target level - profession level.
pub fn odds(content: &ContentDb, gap: i32) -> (f32, f32) {
    let rows = &content.balance.professions.odds;
    let r = rows.iter().find(|r| gap <= r.max_gap).unwrap_or(rows.last().expect("odds table"));
    (r.success, r.crit_fail)
}

pub fn xp_to_next(content: &ContentDb, level: u32) -> f32 {
    let b = &content.balance.professions;
    b.xp_base * b.xp_growth.powi(level.saturating_sub(1) as i32)
}

/// Roll an attempt at something of `target_level`.
pub fn attempt(world: &mut World, content: &ContentDb, who: CharId, prof: &str, target_level: u32) -> Attempt {
    let gap = target_level as i32 - skill(&world.chars[who], prof).level as i32;
    let (success, crit) = odds(content, gap);
    let crit = (crit + prof_stat(world, content, who, prof, Stat::CritFailChance)).clamp(0.0, 1.0 - success);
    let roll = world.rng.unit();
    if roll < success {
        Attempt::Success
    } else if roll < success + crit {
        Attempt::CritFail
    } else {
        Attempt::Failure
    }
}

/// Profession XP from doing the work: most near or above one's level, none 20+ below.
pub fn grant_xp(world: &mut World, content: &ContentDb, who: CharId, prof: &str, target_level: u32, success: bool) {
    let b = &content.balance.professions;
    let s = skill(&world.chars[who], prof);
    let gap = target_level as i32 - s.level as i32;
    let gap_mult = b.xp_level_gap.iter().rev().find(|r| r.min_gap <= gap).map(|r| r.mult).unwrap_or(0.0);
    let passion = b.passion_xp.get(&s.passion).copied().unwrap_or(1.0);
    let learn = 1.0 + world.stat(content, who, Stat::LearnRate, None) + mentor_bonus(world, content, who);
    let mut amount = b.xp_per_attempt * gap_mult * passion * learn;
    if !success {
        amount *= b.failure_xp_mult;
    }
    let entry = world.chars[who].professions.entry(prof.to_string()).or_default();
    entry.xp += amount;
    let before = entry.level;
    while entry.level < 100 && entry.xp >= xp_to_next(content, entry.level) {
        entry.xp -= xp_to_next(content, entry.level);
        entry.level += 1;
    }
    let after = entry.level;
    for perk in content.professions[prof].perks.iter().filter(|p| before < p.level && after >= p.level) {
        world.add_thought(content, who, th::MASTERY, None);
        let text = format!(
            "{} mastered {} {}: {}.",
            world.chars[who].full_name(),
            content.professions[prof].name,
            perk.level,
            perk.name
        );
        world.log(LogCategory::Craft, true, vec![who], text);
    }
}

/// Mentors (and kin who are masters of nothing in particular) help those around them learn.
fn mentor_bonus(world: &World, content: &ContentDb, who: CharId) -> f32 {
    world
        .active_ids()
        .into_iter()
        .filter(|&m| m != who)
        .map(|m| world.stat(content, m, Stat::MentorAura, None))
        .fold(0.0, f32::max)
}

fn work_thought(world: &mut World, content: &ContentDb, who: CharId, prof: &str) {
    let t = match skill(&world.chars[who], prof).passion {
        Passion::Burning => Some(th::LOVING_WORK),
        Passion::Interested => Some(th::ENJOYING_WORK),
        Passion::Averse => Some(th::HATING_WORK),
        Passion::None => None,
    };
    if let Some(t) = t {
        world.add_thought(content, who, t, None);
    }
    crate::faith::deed(world, content, who, Deed::Work(prof.to_string()), 1.0);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatherOutcome {
    pub result: Attempt,
    pub yields: Vec<(String, u32)>,
}

/// Try to harvest a node. A critical failure destroys it.
pub fn gather(world: &mut World, content: &ContentDb, who: CharId, node: &str) -> GatherOutcome {
    let def = content.nodes[node].clone();
    let b = &content.balance.professions;
    let result = attempt(world, content, who, &def.profession, def.level);
    let mut yields = Vec::new();
    if result == Attempt::Success {
        let margin = skill(&world.chars[who], &def.profession).level as f32 - def.level as f32;
        let bonus = 1.0
            + prof_stat(world, content, who, &def.profession, Stat::GatherYield)
            + margin.max(0.0) * b.yield_per_margin;
        let n = (world.rng.range_i(def.yield_range.0 as i64, def.yield_range.1 as i64) as f32 * bonus).round() as u32;
        yields.push((def.material.clone(), n.max(1)));
        if let Some((rare, p)) = &def.rare {
            let p = p
                + prof_stat(world, content, who, &def.profession, Stat::RareFind)
                + margin.max(0.0) * b.rare_per_margin;
            if world.rng.chance(p) {
                yields.push((rare.clone(), 1));
            }
        }
    }
    grant_xp(world, content, who, &def.profession, def.level, result == Attempt::Success);
    work_thought(world, content, who, &def.profession);
    GatherOutcome { result, yields }
}

fn has_inputs(world: &World, content: &ContentDb, recipe: &str) -> bool {
    content.recipes[recipe].inputs.iter().all(|(m, n)| world.stockpile.get(m).copied().unwrap_or(0) >= *n)
}

/// Quality from margin (profession level above the recipe), shifted by CraftQuality.
pub fn roll_quality(world: &mut World, content: &ContentDb, margin: f32) -> Quality {
    let rows = &content.balance.professions.quality_by_margin;
    let row = rows.iter().rev().find(|r| r.min_margin as f32 <= margin).unwrap_or(&rows[0]);
    let weights: Vec<f32> = Quality::ALL.iter().map(|q| row.weights.get(q).copied().unwrap_or(0.0)).collect();
    Quality::ALL[world.rng.weighted(&weights).unwrap_or(1)]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CraftOutcome {
    pub result: Attempt,
    pub item: Option<ItemId>,
}

/// Attempt a recipe now. Consumes inputs (lost on failure). Errors if inputs are missing.
pub fn craft(world: &mut World, content: &ContentDb, who: CharId, recipe: &str) -> Result<CraftOutcome, String> {
    let def = content.recipes.get(recipe).ok_or_else(|| format!("unknown recipe {recipe}"))?.clone();
    let ceiling = crate::hall::station_ceiling(world, content, &def.profession)
        .ok_or_else(|| format!("the hall has no station for {}", content.professions[&def.profession].name))?;
    if !has_inputs(world, content, recipe) {
        return Err(format!("not enough materials for {}", def.name));
    }
    for (m, n) in &def.inputs {
        *world.stockpile.get_mut(m).expect("checked") -= n;
    }
    let result = attempt(world, content, who, &def.profession, def.level);
    let name = world.chars[who].full_name();
    let mut item = None;
    match result {
        Attempt::Success => match &def.output {
            RecipeOutput::Item(i) => {
                let craft_q = prof_stat(world, content, who, &def.profession, Stat::CraftQuality);
                let margin = skill(&world.chars[who], &def.profession).level as f32 - def.level as f32
                    + craft_q * content.balance.professions.craft_quality_margin;
                let q = roll_quality(world, content, margin).min(ceiling);
                let verb = if def.profession == "blacksmithing" { "Forged" } else { "Made" };
                let id = items::create(world, content, i, q, format!("{verb} by {name}."));
                world.items[id].maker = Some(who);
                if q >= Quality::Masterwork {
                    world.add_thought(content, who, th::CRAFTED_MASTERPIECE, None);
                    world.chars[who].renown += 1 + (q == Quality::Legendary) as u32 * 2;
                }
                let iname = items::display_name(content, &world.items[id]);
                world.log(LogCategory::Craft, q >= Quality::Masterwork, vec![who], format!("{name} crafted {iname}."));
                item = Some(id);
            }
            RecipeOutput::Material(m, n) => {
                *world.stockpile.entry(m.clone()).or_default() += n;
                world.log(
                    LogCategory::Craft,
                    false,
                    vec![who],
                    format!("{name} made {n} {}.", content.materials[m].name),
                );
            }
        },
        Attempt::Failure => {
            world.add_thought(content, who, th::BOTCHED_WORK, None);
            world.log(
                LogCategory::Craft,
                false,
                vec![who],
                format!("{name} failed to make {}; the materials are wasted.", def.name),
            );
        }
        Attempt::CritFail => {
            world.add_thought(content, who, th::BOTCHED_WORK, None);
            let text = format!("{name} botched {} badly; the materials are ruined.", def.name);
            world.log(LogCategory::Craft, true, vec![who], text);
            if content.professions[&def.profession].risky
                && world.rng.chance(content.balance.professions.risky_injury_chance)
            {
                crate::injury::injure_random(world, content, who, "a workshop accident");
            }
        }
    }
    grant_xp(world, content, who, &def.profession, def.level, result == Attempt::Success);
    work_thought(world, content, who, &def.profession);
    Ok(CraftOutcome { result, item })
}

fn order_wanted(world: &World, content: &ContentDb, o: &WorkOrder) -> bool {
    // Crafts already underway count toward the order, so crafters don't all pile on.
    let underway = world.craft_progress.values().filter(|(r, _)| *r == o.recipe).count() as u32;
    match o.target {
        OrderTarget::Count(n) => o.done + underway < n,
        OrderTarget::UntilStock(n) => {
            let have = match &content.recipes[&o.recipe].output {
                RecipeOutput::Material(m, _) => world.stockpile.get(m).copied().unwrap_or(0),
                RecipeOutput::Item(i) => {
                    world.items.values().filter(|it| &it.def == i && it.owner.is_none()).count() as u32
                }
            };
            have + underway < n
        }
    }
}

/// Default work priorities: specialists and the passionate work; the averse never do.
pub fn default_priorities(content: &ContentDb, c: &mut Character) {
    for (id, p) in &content.professions {
        // Gathering comes after crafting: it fills the hours when there's nothing to make.
        let base = if p.kind == ProfKind::Gathering { 1 } else { 0 };
        let s = skill(c, id);
        let prio = match s.passion {
            Passion::Averse => 0,
            Passion::Burning => 1 + base,
            _ if s.level >= content.balance.professions.specialist_level => 2 + base,
            Passion::Interested => 3 + base,
            _ => 0,
        };
        if prio > 0 {
            c.work_priority.insert(id.clone(), prio);
        }
    }
}

/// What a work hour at home went to.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkDone {
    Crafting {
        recipe: String,
        finished: bool,
    },
    Repairing,
    /// Index into `content.wilds`, and what was gathered (empty = nothing).
    Gathering {
        site: usize,
        yields: Vec<(String, u32)>,
    },
    Chores,
}

/// What a worker means to do next (so they know where to walk).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkPlan {
    Craft(String),
    Repair,
    /// Index into `content.wilds`.
    Gather(usize),
    Chores,
}

fn priorities(world: &World, who: CharId) -> Vec<String> {
    let mut profs: Vec<(u8, String)> =
        world.chars[who].work_priority.iter().filter(|(_, p)| **p > 0).map(|(k, p)| (*p, k.clone())).collect();
    profs.sort();
    profs.into_iter().map(|(_, p)| p).collect()
}

/// The recipe to continue or start in a profession, if any.
fn recipe_for(world: &World, content: &ContentDb, who: CharId, prof: &str) -> Option<String> {
    match world.craft_progress.get(&who) {
        Some((r, _)) if content.recipes[r].profession == prof => Some(r.clone()),
        _ => world
            .work_orders
            .iter()
            .find(|o| {
                let r = &content.recipes[&o.recipe];
                // Don't gamble scarce materials on work you'll probably botch.
                let gap = r.level as i32 - skill(&world.chars[who], prof).level as i32;
                r.profession == prof
                    && crate::hall::station_ceiling(world, content, prof).is_some()
                    && odds(content, gap).0 >= content.balance.professions.min_order_success
                    && order_wanted(world, content, o)
                    && has_inputs(world, content, &o.recipe)
            })
            .map(|o| o.recipe.clone()),
    }
}

/// A site in the wilds with harvests left today for a gathering profession.
fn wild_site_for(world: &World, content: &ContentDb, prof: &str) -> Option<usize> {
    let today = world.day();
    (0..content.wilds.len()).find(|&i| {
        let s = &content.wilds[i];
        let used = world.wild_harvests.get(&i).filter(|(d, _)| *d == today).map_or(0, |(_, n)| *n);
        content.nodes[&s.node].profession == prof && used < s.daily
    })
}

fn gear_needs_repair(world: &World, content: &ContentDb) -> bool {
    let max = content.balance.loot.max_durability;
    world.items.values().any(|i| i.owner.is_some() && i.durability < max)
}

/// What a worker would do now, by work priority: craft for work orders (smiths also repair
/// gear), gather in the wilds, or do chores.
pub fn plan_work(world: &World, content: &ContentDb, who: CharId) -> WorkPlan {
    for prof in priorities(world, who) {
        if content.professions[&prof].kind == ProfKind::Gathering {
            if let Some(site) = wild_site_for(world, content, &prof) {
                return WorkPlan::Gather(site);
            }
            continue;
        }
        if let Some(r) = recipe_for(world, content, who, &prof) {
            return WorkPlan::Craft(r);
        }
        if prof == "blacksmithing" && gear_needs_repair(world, content) {
            return WorkPlan::Repair;
        }
    }
    WorkPlan::Chores
}

/// One hour of work at home on whatever `plan_work` picks now.
pub fn work_hour(world: &mut World, content: &ContentDb, who: CharId) -> WorkDone {
    match plan_work(world, content, who) {
        WorkPlan::Gather(site) => gather_wilds(world, content, who, site),
        WorkPlan::Craft(r) => {
            let prof = content.recipes[&r].profession.clone();
            let speed = 1.0 + prof_stat(world, content, who, &prof, Stat::WorkSpeed);
            let done = world.craft_progress.get(&who).map(|(_, h)| *h).unwrap_or(0.0) + speed;
            let finished = done >= content.recipes[&r].hours;
            if finished {
                world.craft_progress.remove(&who);
                if craft(world, content, who, &r).is_ok()
                    && let Some(o) = world.work_orders.iter_mut().find(|o| o.recipe == r)
                {
                    o.done += 1;
                }
            } else {
                world.craft_progress.insert(who, (r.clone(), done));
            }
            WorkDone::Crafting { recipe: r, finished }
        }
        WorkPlan::Repair => {
            repair_hour(world, content, who);
            WorkDone::Repairing
        }
        WorkPlan::Chores => WorkDone::Chores,
    }
}

/// Work a site in the wilds for an hour. The haul goes to the stockpile (the caller may
/// have the worker carry it there).
fn gather_wilds(world: &mut World, content: &ContentDb, who: CharId, site: usize) -> WorkDone {
    let today = world.day();
    let out = gather(world, content, who, &content.wilds[site].node);
    let mut yields = Vec::new();
    if out.result == Attempt::Success {
        let n = world.wild_harvests.get(&site).filter(|(d, _)| *d == today).map_or(0, |(_, n)| *n) + 1;
        world.wild_harvests.insert(site, (today, n));
        for (m, k) in &out.yields {
            *world.stockpile.entry(m.clone()).or_default() += k;
            yields.push((m.clone(), *k));
        }
    }
    WorkDone::Gathering { site, yields }
}

/// A smith restores durability to the guild's gear. Returns false if nothing needed it.
fn repair_hour(world: &mut World, content: &ContentDb, who: CharId) -> bool {
    let max = content.balance.loot.max_durability;
    let level = skill(&world.chars[who], "blacksmithing").level as f32;
    let mut points = content.balance.professions.repair_points_per_hour * (1.0 + level / 50.0);
    let mut worked = false;
    for (_, item) in world.items.iter_mut().filter(|(_, i)| i.owner.is_some() && i.durability < max) {
        let fix = (max - item.durability).min(points);
        item.durability += fix;
        points -= fix;
        worked = true;
        if points <= 0.0 {
            break;
        }
    }
    if worked {
        grant_xp(world, content, who, "blacksmithing", (level as u32).saturating_sub(5), true);
    }
    worked
}

/// Best medic among a group (by medicine level), if any.
pub fn best_medic(world: &World, group: &[CharId]) -> Option<(CharId, u32)> {
    group.iter().map(|&c| (c, skill(&world.chars[c], "medicine").level)).max_by_key(|(_, l)| *l)
}

/// Doctors at home speed up healing in the infirmary.
pub fn daily_medicine(world: &mut World, content: &ContentDb) {
    let home: Vec<CharId> = world.ids_where(|c| c.is_active() && c.activity != crate::content::Activity::Expedition);
    let Some((medic, level)) = best_medic(world, &home) else { return };
    let infirmary = crate::hall::restore_mult(world, content, crate::content::Activity::Recovering);
    let bonus = level as f32 / 100.0 * content.balance.professions.medicine_heal_bonus * infirmary;
    let mut treated = 0;
    for id in world.ids_where(|c| c.is_alive() && c.injuries.iter().any(|i| i.days_left.is_some())) {
        for inj in world.chars[id].injuries.iter_mut() {
            if let Some(d) = inj.days_left.as_mut()
                && *d > 1
                && world.rng.chance(bonus)
            {
                *d -= 1;
                treated += 1;
            }
        }
    }
    if treated > 0 {
        grant_xp(world, content, medic, "medicine", level, true);
    }
}

/// Random starting skills for a new character.
pub fn random_skills(world: &mut World, content: &ContentDb, c: &mut Character) {
    let b = &content.balance.professions;
    let ids: Vec<String> = content.professions.keys().cloned().collect();
    let n = world.rng.range_i(b.trained_professions.0 as i64, b.trained_professions.1 as i64);
    for _ in 0..n {
        let p = ids[world.rng.index(ids.len())].clone();
        let level = world.rng.range_i(b.trained_level.0 as i64, b.trained_level.1 as i64) as u32;
        let passions = [Passion::Interested, Passion::Burning];
        let w: Vec<f32> = passions.iter().map(|p| b.passion_chances.get(p).copied().unwrap_or(0.0)).collect();
        let roll = world.rng.unit();
        let passion = if roll < w[0] {
            Passion::Interested
        } else if roll < w[0] + w[1] {
            Passion::Burning
        } else {
            Passion::None
        };
        c.professions.insert(p, ProfSkill { level, xp: 0.0, passion });
    }
    if world.rng.chance(b.passion_chances.get(&Passion::Averse).copied().unwrap_or(0.0)) {
        let p = ids[world.rng.index(ids.len())].clone();
        c.professions.entry(p).or_default().passion = Passion::Averse;
    }
    default_priorities(content, c);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{self, Spawn};

    fn smith(level: u32) -> (ContentDb, World, CharId) {
        let content = ContentDb::builtin();
        let mut w = World::new(9);
        crate::hall::init(&mut w, &content);
        let id = generate::spawn_random(&mut w, &content, &Spawn::adult(10));
        let c = &mut w.chars[id];
        c.traits.clear();
        c.professions.clear();
        c.professions.insert("blacksmithing".into(), ProfSkill { level, xp: 0.0, passion: Passion::None });
        c.professions.insert("mining".into(), ProfSkill { level, xp: 0.0, passion: Passion::None });
        (content, w, id)
    }

    #[test]
    fn odds_follow_the_gap_table() {
        let content = ContentDb::builtin();
        assert_eq!(odds(&content, -5), (1.0, 0.0));
        assert_eq!(odds(&content, 5), (0.8, 0.02));
        assert_eq!(odds(&content, 60), (0.05, 0.35));
    }

    #[test]
    fn low_level_miner_often_destroys_a_high_vein() {
        let (content, mut w, id) = smith(5);
        let crits = (0..400)
            .filter(|_| {
                w.chars[id].professions.get_mut("mining").unwrap().level = 5;
                gather(&mut w, &content, id, "emberite_vein").result == Attempt::CritFail
            })
            .count();
        assert!(crits > 60, "expected many critical failures, got {crits}/400");
        let (content, mut w, id) = smith(70);
        let ok = (0..100).filter(|_| gather(&mut w, &content, id, "emberite_vein").result == Attempt::Success).count();
        assert_eq!(ok, 100, "a master never fails a node below their level");
    }

    #[test]
    fn no_xp_for_trivial_work_and_passion_multiplies() {
        let (content, mut w, id) = smith(60);
        grant_xp(&mut w, &content, id, "mining", 30, true);
        assert_eq!(skill(&w.chars[id], "mining").xp, 0.0, "20+ levels below teaches nothing");
        grant_xp(&mut w, &content, id, "mining", 60, true);
        let plain = skill(&w.chars[id], "mining").xp;
        w.chars[id].professions.get_mut("mining").unwrap().xp = 0.0;
        w.chars[id].professions.get_mut("mining").unwrap().passion = Passion::Burning;
        grant_xp(&mut w, &content, id, "mining", 60, true);
        assert!(skill(&w.chars[id], "mining").xp > plain * 2.0);
    }

    #[test]
    fn crafting_quality_rises_with_margin_and_signs_the_item() {
        let avg = |level: u32| {
            let (content, mut w, id) = smith(level);
            let mut total = 0;
            for _ in 0..60 {
                w.stockpile.insert("iron_ore".into(), 100);
                if let Ok(CraftOutcome { item: Some(i), .. }) = craft(&mut w, &content, id, "craft_iron_cuirass") {
                    total += w.items[i].quality as u32;
                    assert_eq!(w.items[i].maker, Some(id));
                    assert!(w.items[i].history[0].contains("Forged by"));
                }
                w.chars[id].professions.get_mut("blacksmithing").unwrap().level = level;
            }
            total
        };
        assert!(avg(80) > avg(26));
    }

    #[test]
    fn work_orders_get_done_at_home() {
        let (content, mut w, id) = smith(60);
        w.chars[id].work_priority.insert("blacksmithing".into(), 1);
        w.stockpile.insert("copper_ore".into(), 20);
        w.work_orders.push(WorkOrder {
            recipe: "craft_repair_kit".into(),
            target: OrderTarget::UntilStock(3),
            done: 0,
        });
        for _ in 0..20 {
            work_hour(&mut w, &content, id);
        }
        assert_eq!(w.stockpile.get("repair_kit").copied(), Some(3));
    }
}
