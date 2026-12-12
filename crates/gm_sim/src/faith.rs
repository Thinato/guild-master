//! Gods, favor, personal blessings, divine wrath, conversions, and the Divine Tides.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::calendar;
use crate::character::{CharId, LifeStatus};
use crate::content::{ContentDb, Deed, TraitFlag};
use crate::rng::Rng;
use crate::stats::{self, Domain, Modifier, Stat};
use crate::world::{LogCategory, World};

pub mod th {
    pub use crate::ids::thought::{BLESSED, CONVERTED, CRISIS_OF_FAITH, CURSED, FAITH_CLASH};
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tide {
    pub patch: u32,
    pub season: String,
    pub ascendant: Vec<String>,
    pub waning: Vec<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TideState {
    pub current: Option<Tide>,
    /// Announced by omens, takes effect at the next season change.
    pub pending: Option<Tide>,
    pub patches: u32,
}

fn has_flag(world: &World, content: &ContentDb, who: CharId, flag: TraitFlag) -> bool {
    world.chars[who].traits.iter().any(|t| content.trait_has_flag(t, flag))
}

/// Pick a starting god (None for the faithless), weighted by each god's worship weight.
pub fn pick_god(content: &ContentDb, rng: &mut Rng, traits: &[String]) -> Option<String> {
    if traits.iter().any(|t| content.trait_has_flag(t, TraitFlag::CannotBeBlessed)) {
        return None;
    }
    if rng.chance(content.balance.faith.faithless_chance) {
        return None;
    }
    let gods: Vec<&crate::content::GodDef> = content.gods.values().collect();
    let w: Vec<f32> = gods.iter().map(|g| g.worship_weight).collect();
    rng.weighted(&w).map(|i| gods[i].id.clone())
}

pub fn god_tags(content: &ContentDb, god: Option<&str>) -> Vec<String> {
    god.and_then(|g| content.gods.get(g)).map(|g| g.spec_tags.clone()).unwrap_or_default()
}

/// A character did something; their god reacts (favor up or down).
pub fn deed(world: &mut World, content: &ContentDb, who: CharId, deed: Deed, magnitude: f32) {
    let Some(god) = world.chars.get(who).and_then(|c| c.god.clone()) else { return };
    let Some(value) = content.gods[&god].deeds.get(&deed).copied() else { return };
    let gain = 1.0 + world.stat(content, who, Stat::FavorGain, None).max(-0.9);
    let f = &content.balance.faith;
    let c = &mut world.chars[who];
    c.favor = (c.favor + value * magnitude * gain).clamp(f.favor_min, f.favor_max);
}

/// Extra argument chance between two people because of faith (zealots vs. other gods).
pub fn friction(world: &World, content: &ContentDb, a: CharId, b: CharId) -> f32 {
    let (ga, gb) = (&world.chars[a].god, &world.chars[b].god);
    if ga.is_some() && gb.is_some() && ga != gb && has_flag(world, content, a, TraitFlag::ClashesWithRivalFaiths) {
        content.balance.faith.zealot_friction
    } else {
        0.0
    }
}

pub fn same_faith(world: &World, a: CharId, b: CharId) -> bool {
    let (ga, gb) = (&world.chars[a].god, &world.chars[b].god);
    ga.is_some() && ga == gb
}

/// World-wide modifiers from the current Divine Tide.
pub fn tide_modifiers<'a>(world: &World, content: &'a ContentDb) -> Vec<&'a Modifier> {
    let Some(t) = &world.tides.current else { return Vec::new() };
    let boons = t.ascendant.iter().filter_map(|g| content.gods.get(g)).flat_map(|g| &g.tide_boon);
    let banes = t.waning.iter().filter_map(|g| content.gods.get(g)).flat_map(|g| &g.tide_bane);
    boons.chain(banes).collect()
}

pub fn tide_stat(world: &World, content: &ContentDb, stat: Stat, domain: Option<Domain>) -> f32 {
    stats::sum(tide_modifiers(world, content), stat, domain)
}

/// Daily faith step: favor drift, blessings, wrath, conversions, tides.
pub fn daily(world: &mut World, content: &ContentDb) {
    let f = &content.balance.faith;
    let today = world.day();
    let forgotten = world
        .chars
        .values()
        .filter(|c| {
            matches!(c.status, LifeStatus::Dead { day, .. } if today - day >= f.forgotten_dead_days) && !c.funeral_held
        })
        .count();
    for id in world.ids_where(|c| c.is_active() && c.god.is_some()) {
        let c = &mut world.chars[id];
        c.favor -= c.favor.signum() * f.favor_decay_per_day.min(c.favor.abs());
        if world.gold >= f.hoard_gold_threshold {
            deed(world, content, id, Deed::HoardGold, 1.0);
        }
        if forgotten > 0 {
            deed(world, content, id, Deed::ForgottenDead, forgotten.min(3) as f32);
        }
        roll_blessing_or_wrath(world, content, id);
    }
    tides_daily(world, content);
}

fn roll_blessing_or_wrath(world: &mut World, content: &ContentDb, id: CharId) {
    let f = &content.balance.faith;
    let favor = world.chars[id].favor;
    let god_id = world.chars[id].god.clone().expect("has god");
    let god = &content.gods[&god_id];
    let name = world.chars[id].full_name();
    if favor >= f.blessing_threshold && !has_flag(world, content, id, TraitFlag::CannotBeBlessed) {
        let p = f.blessing_chance * (favor - f.blessing_threshold) / (f.favor_max - f.blessing_threshold);
        if world.rng.chance(p) {
            let effect = world.rng.pick(&god.blessings).expect("validated").clone();
            let power = 1.0 + world.stat(content, id, Stat::BlessingPower, None);
            world.add_effect(content, id, &effect, None, power);
            world.add_thought(content, id, th::BLESSED, None);
            world.chars[id].favor -= f.blessing_favor_cost;
            let ename = &content.effects[&effect].name;
            world.log(LogCategory::Faith, true, vec![id], format!("{} blesses {name}: {ename}.", god.name));
        }
    } else if favor <= f.wrath_threshold
        && !has_flag(world, content, id, TraitFlag::ImmuneToWrath)
        && world.rng.chance(f.wrath_chance)
    {
        if favor <= f.crisis_threshold && world.rng.chance(f.conversion_chance) {
            convert(world, content, id);
            return;
        }
        let effect = world.rng.pick(&god.wrath).expect("validated").clone();
        world.add_effect(content, id, &effect, None, 1.0);
        world.add_thought(content, id, th::CURSED, None);
        if favor <= f.crisis_threshold {
            world.add_thought(content, id, th::CRISIS_OF_FAITH, None);
        }
        let ename = &content.effects[&effect].name;
        world.log(LogCategory::Faith, true, vec![id], format!("{}'s wrath falls on {name}: {ename}.", god.name));
    }
}

/// Crisis of faith ends in conversion to a god that better fits who they have become.
pub fn convert(world: &mut World, content: &ContentDb, id: CharId) {
    let old = world.chars[id].god.clone();
    let c = &world.chars[id];
    let spec_tags: Vec<String> =
        c.spec.as_deref().and_then(|s| content.classes[&c.class].spec(s)).map(|s| s.tags.clone()).unwrap_or_default();
    let gods: Vec<&crate::content::GodDef> = content.gods.values().filter(|g| Some(&g.id) != old.as_ref()).collect();
    let w: Vec<f32> =
        gods.iter().map(|g| 1.0 + g.spec_tags.iter().filter(|t| spec_tags.contains(t)).count() as f32).collect();
    let Some(i) = world.rng.weighted(&w) else { return };
    let new = gods[i];
    world.chars[id].god = Some(new.id.clone());
    world.chars[id].favor = content.balance.faith.converted_favor;
    world.add_thought(content, id, th::CONVERTED, None);
    let old_name = old.as_deref().map(|g| content.gods[g].name.as_str()).unwrap_or("no god");
    let text =
        format!("{} abandons {old_name} and now follows {}, {}.", world.chars[id].full_name(), new.name, new.title);
    world.log(LogCategory::Faith, true, vec![id], text);
}

/// Total worship per god: guild members plus the wider world.
pub fn worship(world: &World, content: &ContentDb) -> BTreeMap<String, f32> {
    let mut w: BTreeMap<String, f32> = content.gods.keys().map(|g| (g.clone(), 0.0)).collect();
    for (g, v) in &content.balance.faith.world_worship {
        *w.entry(g.clone()).or_default() += v;
    }
    for (g, v) in &world.npc_worship {
        *w.entry(g.clone()).or_default() += v;
    }
    for c in world.chars.values().filter(|c| c.is_active()) {
        if let Some(g) = &c.god {
            *w.entry(g.clone()).or_default() += 1.0;
        }
    }
    w
}

fn tides_daily(world: &mut World, content: &ContentDb) {
    let cal = &content.balance.calendar;
    let date = calendar::date(cal, world.tick);
    let omen_day = cal.days_per_season.saturating_sub(content.balance.faith.omen_days) + 1;
    if date.day == omen_day && world.tides.pending.is_none() {
        let next_season = cal.seasons[(date.season + 1) % cal.seasons.len()].clone();
        let tide = choose_tide(world, content, next_season);
        let text = format!("Omens of a Divine Tide:\n{}", tide.notes);
        world.tides.pending = Some(tide);
        world.log(LogCategory::Faith, true, vec![], text);
    }
    if date.day == 1 && world.tick > 0 {
        let tide = match world.tides.pending.take() {
            Some(t) => t,
            None => choose_tide(world, content, cal.seasons[date.season].clone()),
        };
        let names = |ids: &[String]| ids.iter().map(|g| content.gods[g].name.clone()).collect::<Vec<_>>().join(" and ");
        let text = format!(
            "The Divine Tide turns (patch {}). {} ascend{}; {} wane{}.",
            tide.patch,
            names(&tide.ascendant),
            if tide.ascendant.len() == 1 { "s" } else { "" },
            names(&tide.waning),
            if tide.waning.len() == 1 { "s" } else { "" },
        );
        world.tides.current = Some(tide);
        world.log(LogCategory::Faith, true, vec![], text);
    }
}

/// Decide the next Tide. Unpopular gods are hungry (likely to ascend); popular ones complacent.
pub fn choose_tide(world: &mut World, content: &ContentDb, season: String) -> Tide {
    let f = &content.balance.faith;
    let worship = worship(world, content);
    let total: f32 = worship.values().sum::<f32>().max(1.0);
    let gods: Vec<String> = worship.keys().cloned().collect();
    let share: Vec<f32> = gods.iter().map(|g| (worship[g] / total).max(0.01)).collect();
    let count = world.rng.range_i(f.tide_gods_min as i64, f.tide_gods_max as i64) as usize;
    let mut asc_w: Vec<f32> = share.iter().map(|s| (1.0 / s).powf(f.hunger_exponent)).collect();
    let mut wane_w: Vec<f32> = share.iter().map(|s| s.powf(f.hunger_exponent)).collect();
    let last = world.tides.pending.as_ref().or(world.tides.current.as_ref());
    for (i, g) in gods.iter().enumerate() {
        if last.is_some_and(|t| t.ascendant.contains(g) || t.waning.contains(g)) {
            asc_w[i] *= f.repeat_damping;
            wane_w[i] *= f.repeat_damping;
        }
    }
    let (mut ascendant, mut waning) = (Vec::new(), Vec::new());
    for _ in 0..count.min(gods.len() / 2) {
        if let Some(i) = world.rng.weighted(&asc_w) {
            ascendant.push(gods[i].clone());
            asc_w[i] = 0.0;
            wane_w[i] = 0.0;
        }
        if let Some(i) = world.rng.weighted(&wane_w) {
            waning.push(gods[i].clone());
            asc_w[i] = 0.0;
            wane_w[i] = 0.0;
        }
    }
    world.tides.patches += 1;
    let patch = world.tides.patches;
    let notes = patch_notes(content, patch, &season, &ascendant, &waning);
    Tide { patch, season, ascendant, waning, notes }
}

fn describe(m: &Modifier) -> String {
    let what = match (m.stat, m.domain) {
        (Stat::Damage, Some(d)) => format!("{d:?} damage"),
        (Stat::Damage, None) => "All damage".into(),
        (Stat::Healing, _) => "Healing".into(),
        (Stat::CritChance, _) => "Critical strike chance".into(),
        (Stat::Haste, _) => "Cooldown recovery".into(),
        (Stat::MistakeChance, _) => "Mistakes during boss mechanics".into(),
        (Stat::LootLuck, _) => "Loot quality".into(),
        (s, _) => format!("{s:?}"),
    };
    let verb = if m.value >= 0.0 { "increased" } else { "reduced" };
    format!("{what} {verb} by {:.0}%", m.value.abs() * 100.0)
}

/// Divine omens written like MMO patch notes.
pub fn patch_notes(content: &ContentDb, patch: u32, season: &str, ascendant: &[String], waning: &[String]) -> String {
    let mut s = format!("PATCH 0.{patch} — \"Season of {season}\"\n");
    for g in ascendant.iter().map(|g| &content.gods[g]) {
        s.push_str(&format!("  [ASCENDANT] {}, {} — {}\n", g.name, g.title, g.omen));
        for m in &g.tide_boon {
            s.push_str(&format!("    • {}.\n", describe(m)));
        }
    }
    for g in waning.iter().map(|g| &content.gods[g]) {
        s.push_str(&format!("  [WANING] {}, {}\n", g.name, g.title));
        for m in &g.tide_bane {
            s.push_str(&format!("    • {}.\n", describe(m)));
        }
    }
    s.push_str("  Known issues: the gods do not take feedback.");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{self, Spawn};

    fn one(seed: u64) -> (ContentDb, World, CharId) {
        let content = ContentDb::builtin();
        let mut w = World::new(seed);
        let id = generate::spawn_random(&mut w, &content, &Spawn::adult(10));
        w.chars[id].traits.retain(|t| t != "faithless");
        w.chars[id].god = Some("solmara".into());
        w.chars[id].favor = 0.0;
        (content, w, id)
    }

    #[test]
    fn deeds_move_favor_both_ways() {
        let (content, mut w, id) = one(1);
        deed(&mut w, &content, id, Deed::KillUndead, 1.0);
        let up = w.chars[id].favor;
        assert!(up > 0.0);
        deed(&mut w, &content, id, Deed::Necromancy, 1.0);
        assert!(w.chars[id].favor < up);
        // Gods ignore deeds they do not care about.
        let before = w.chars[id].favor;
        deed(&mut w, &content, id, Deed::Duel, 1.0);
        assert_eq!(w.chars[id].favor, before);
    }

    #[test]
    fn high_favor_brings_blessings_low_favor_wrath() {
        let (content, mut w, id) = one(2);
        let mut blessed = false;
        for _ in 0..200 {
            w.chars[id].favor = 100.0;
            roll_blessing_or_wrath(&mut w, &content, id);
            blessed |= w.chars[id].effects.iter().any(|e| content.gods["solmara"].blessings.contains(&e.id));
        }
        assert!(blessed);
        w.chars[id].effects.clear();
        let mut cursed_or_converted = false;
        for _ in 0..200 {
            w.chars[id].favor = -60.0;
            w.chars[id].god = Some("solmara".into());
            roll_blessing_or_wrath(&mut w, &content, id);
            cursed_or_converted |= !w.chars[id].effects.is_empty();
        }
        assert!(cursed_or_converted);
    }

    #[test]
    fn faithless_are_never_blessed() {
        let (content, mut w, id) = one(3);
        w.chars[id].traits = vec!["faithless".into()];
        for _ in 0..300 {
            w.chars[id].favor = 100.0;
            roll_blessing_or_wrath(&mut w, &content, id);
        }
        assert!(w.chars[id].effects.is_empty());
    }

    #[test]
    fn tides_modify_stats_and_read_like_patch_notes() {
        let (content, mut w, id) = one(4);
        let base = w.stat(&content, id, Stat::Damage, Some(Domain::Fire));
        w.tides.current = Some(Tide {
            patch: 1,
            season: "Summer".into(),
            ascendant: vec!["solmara".into()],
            waning: vec!["velith".into()],
            notes: String::new(),
        });
        assert!(w.stat(&content, id, Stat::Damage, Some(Domain::Fire)) > base + 0.15);
        assert!(
            w.stat(&content, id, Stat::Damage, Some(Domain::Frost)) < 0.0 + w.stat(&content, id, Stat::Damage, None)
        );
        let notes = patch_notes(&content, 3, "Summer", &["solmara".into()], &["velith".into()]);
        assert!(notes.contains("PATCH 0.3") && notes.contains("Fire damage increased by 20%"), "{notes}");
    }

    #[test]
    fn unpopular_gods_ascend_more_often() {
        let (content, mut w, _) = one(5);
        let mut counts: BTreeMap<String, u32> = BTreeMap::new();
        for _ in 0..400 {
            for g in choose_tide(&mut w, &content, "Spring".into()).ascendant {
                *counts.entry(g).or_default() += 1;
            }
        }
        // Morrow has the least world worship, Solmara the most.
        assert!(counts.get("morrow").copied().unwrap_or(0) > counts.get("solmara").copied().unwrap_or(0), "{counts:?}");
    }
}
