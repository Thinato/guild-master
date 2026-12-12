//! Character generation: recruits, starting guild, children.

use std::collections::BTreeMap;

use crate::character::{CharId, Character, LifeStatus};
use crate::content::{Activity, ContentDb, Need};
use crate::world::World;

/// Parameters for spawning a character.
#[derive(Debug, Clone)]
pub struct Spawn {
    pub level_range: (u32, u32),
    pub age_range: (u32, u32),
    pub family_name: Option<String>,
    pub class: Option<String>,
    pub status: LifeStatus,
}

impl Spawn {
    pub fn adult(level: u32) -> Spawn {
        Spawn {
            level_range: (level, level),
            age_range: (18, 48),
            family_name: None,
            class: None,
            status: LifeStatus::Active,
        }
    }
}

pub fn random_traits(world: &mut World, content: &ContentDb) -> Vec<String> {
    let count = world.rng.range_i(2, 3) as usize;
    let all: Vec<&String> = content.traits.keys().collect();
    let mut out: Vec<String> = Vec::new();
    for _ in 0..20 {
        if out.len() >= count {
            break;
        }
        let t = all[world.rng.index(all.len())];
        let def = &content.traits[t];
        if out.contains(t) || out.iter().any(|o| def.conflicts.contains(o) || content.traits[o].conflicts.contains(t)) {
            continue;
        }
        out.push(t.clone());
    }
    out
}

pub fn random_class(world: &mut World, content: &ContentDb) -> String {
    let classes: Vec<&crate::content::ClassDef> = content.classes.values().collect();
    let weights: Vec<f32> = classes.iter().map(|c| c.weight).collect();
    let i = world.rng.weighted(&weights).unwrap_or(0);
    classes[i].id.clone()
}

pub fn spawn_random(world: &mut World, content: &ContentDb, spawn: &Spawn) -> CharId {
    // Avoid two living people sharing a first name (keeps logs and the UI readable).
    let taken: Vec<&str> = world.chars.values().filter(|c| c.is_alive()).map(|c| c.name.as_str()).collect();
    let free: Vec<&String> = content.names.first.iter().filter(|n| !taken.contains(&n.as_str())).collect();
    let name = match world.rng.pick(&free) {
        Some(n) => (*n).clone(),
        None => world.rng.pick(&content.names.first).cloned().unwrap_or_default(),
    };
    let family_name =
        spawn.family_name.clone().unwrap_or_else(|| world.rng.pick(&content.names.family).cloned().unwrap_or_default());
    let class = spawn.class.clone().unwrap_or_else(|| random_class(world, content));
    let traits = random_traits(world, content);
    let level = world.rng.range_i(spawn.level_range.0 as i64, spawn.level_range.1 as i64) as u32;
    let age = world.rng.range_i(spawn.age_range.0 as i64, spawn.age_range.1 as i64);
    let per_year = crate::calendar::days_per_year(&content.balance.calendar);
    let birth_day = world.day() - age * per_year - world.rng.range_i(0, per_year - 1);
    let god = crate::faith::pick_god(content, &mut world.rng, &traits);
    let faith_tags = crate::faith::god_tags(content, god.as_deref());
    let (preferred_spec, hated_spec) =
        crate::specs::derive_preference(content, &mut world.rng, &class, &traits, &faith_tags);
    let (lo, hi) = content.balance.faith.start_favor;
    let favor = if god.is_some() { world.rng.range_f(lo, hi) } else { 0.0 };
    let mut needs = BTreeMap::new();
    for n in Need::ALL {
        needs.insert(n, world.rng.range_f(0.6, 1.0));
    }
    let c = Character {
        name,
        family_name,
        birth_day,
        class,
        level,
        xp: 0.0,
        spec: None,
        preferred_spec,
        hated_spec,
        spec_forced_count: 0,
        traits,
        needs,
        thoughts: Vec::new(),
        effects: Vec::new(),
        mood: content.balance.mood.baseline,
        status: spawn.status.clone(),
        activity: Activity::Leisure,
        parents: Vec::new(),
        god,
        favor,
        died_to: None,
        funeral_held: false,
        vendetta: None,
        injuries: Vec::new(),
        equipment: BTreeMap::new(),
        loot_count: 0,
        joined_day: world.day(),
        professions: BTreeMap::new(),
        work_priority: BTreeMap::new(),
        renown: 0,
        sulk_until: 0,
        last_break_day: -1000,
    };
    let mut c = c;
    crate::professions::random_skills(world, content, &mut c);
    world.chars.insert(c)
}
