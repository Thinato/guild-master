//! Injuries: body region + affliction, healing over days, occasional lasting scars.

use serde::{Deserialize, Serialize};

use crate::character::CharId;
use crate::content::ContentDb;
use crate::stats::{self, Domain, Stat};
use crate::world::{LogCategory, World};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Injury {
    pub id: String,
    /// None = a healed scar with lasting (milder) effects.
    pub days_left: Option<u32>,
    pub source: String,
}

pub fn injure(world: &mut World, content: &ContentDb, who: CharId, id: &str, source: &str) {
    let def = &content.injuries[id];
    let days = world.rng.range_i(def.heal_days.0 as i64, def.heal_days.1 as i64) as u32;
    world.chars[who].injuries.push(Injury {
        id: id.to_string(),
        days_left: Some(days.max(1)),
        source: source.to_string(),
    });
    let text = format!(
        "{} suffered a {} ({source}); {days} days to heal.",
        world.chars[who].full_name(),
        def.name.to_lowercase()
    );
    world.log(LogCategory::Combat, def.severe, vec![who], text);
}

pub fn injure_random(world: &mut World, content: &ContentDb, who: CharId, source: &str) -> String {
    let ids: Vec<&String> = content.injuries.keys().collect();
    let id = ids[world.rng.index(ids.len())].clone();
    injure(world, content, who, &id, source);
    id
}

pub fn is_laid_up(world: &World, content: &ContentDb, who: CharId) -> bool {
    world.chars[who].injuries.iter().any(|i| i.days_left.is_some() && content.injuries[&i.id].severe)
}

pub fn stat(world: &World, content: &ContentDb, who: CharId, stat: Stat, domain: Option<Domain>) -> f32 {
    world.chars[who]
        .injuries
        .iter()
        .map(|i| {
            let def = &content.injuries[&i.id];
            let mods = if i.days_left.is_some() { &def.modifiers } else { &def.scar_modifiers };
            stats::sum(mods, stat, domain)
        })
        .sum()
}

/// Heal a day; finished injuries either vanish or leave a scar.
pub fn daily(world: &mut World, content: &ContentDb) {
    for id in world.ids_where(|c| c.is_alive() && !c.injuries.is_empty()) {
        let mut healed = Vec::new();
        for inj in world.chars[id].injuries.iter_mut() {
            if let Some(d) = inj.days_left.as_mut() {
                *d = d.saturating_sub(1);
                if *d == 0 {
                    healed.push(inj.id.clone());
                }
            }
        }
        for h in healed {
            let def = &content.injuries[&h];
            let scar = world.rng.chance(def.scar_chance) && !def.scar_modifiers.is_empty();
            let c = &mut world.chars[id];
            let pos = c.injuries.iter().position(|i| i.id == h && i.days_left == Some(0)).expect("healed injury");
            if scar {
                c.injuries[pos].days_left = None;
            } else {
                c.injuries.remove(pos);
            }
            let tail = if scar { ", but it left a lasting scar" } else { "" };
            let text = format!("{} recovered from a {}{tail}.", c.full_name(), def.name.to_lowercase());
            world.log(LogCategory::Life, false, vec![id], text);
        }
    }
}
