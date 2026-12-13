//! Needs, situational thoughts and mood.

use crate::character::{CharId, Character, Thought};
use crate::content::{Activity, ContentDb, Need};
use crate::ids::thought as th;
use crate::world::World;

/// Decay needs by one hour and restore those the current activity satisfies.
pub fn update_needs(world: &mut World, content: &ContentDb, who: CharId) {
    let activity = world.chars[who].activity;
    let room =
        crate::hall::restore_mult(world, content, activity) * world.doing.get(&who).map_or(1.0, |d| d.restore_mult);
    if content.balance.activity_restores.contains_key(&activity)
        && let Some(t) = crate::hall::activity_thought(world, content, activity)
    {
        world.add_thought(content, who, &t, None);
    }
    let c = &mut world.chars[who];
    for def in &content.balance.needs {
        let v = c.needs.entry(def.need).or_insert(1.0);
        *v = (*v - def.decay).max(0.0);
    }
    if let Some(restores) = content.balance.activity_restores.get(&c.activity) {
        for (need, amount) in restores {
            let v = c.needs.entry(*need).or_insert(1.0);
            *v = (*v + amount * room).min(1.0);
        }
    }
}

pub fn restore_need(c: &mut Character, need: Need, amount: f32) {
    let v = c.needs.entry(need).or_insert(1.0);
    *v = (*v + amount).clamp(0.0, 1.0);
}

/// Situational thought ids that currently apply to a character.
fn situational(content: &ContentDb, c: &Character) -> Vec<&'static str> {
    let mut out = Vec::new();
    if c.injuries.iter().any(|i| i.days_left.is_some() && content.injuries[&i.id].severe) {
        out.push(th::INJURED);
    }
    if let Some(spec) = &c.spec {
        if c.preferred_spec.as_ref() == Some(spec) {
            out.push(th::PLAYING_MY_CALLING);
        } else {
            if c.hated_spec.as_ref() == Some(spec) {
                out.push(th::HATED_SPEC);
            }
            if c.traits.iter().any(|t| content.trait_has_flag(t, crate::content::TraitFlag::NeverAcceptsSpec)) {
                out.push(th::RESENT_SPEC);
            }
        }
    }
    out
}

/// Expire old memories/effects, rebuild situational thoughts and recompute mood.
pub fn refresh(world: &mut World, content: &ContentDb, who: CharId) {
    let loot_thoughts = crate::loot::situational(world, who);
    let now = world.tick;
    let c = &mut world.chars[who];
    c.thoughts.retain(|t| t.expires.is_some_and(|e| e > now));
    c.effects.retain(|e| e.expires > now);

    let mut add: Vec<String> = Vec::new();
    if c.activity != Activity::Expedition {
        for def in &content.balance.needs {
            let v = c.need(def.need);
            if v < def.critical {
                add.push(def.critical_thought.clone());
            } else if v < def.low {
                add.push(def.low_thought.clone());
            }
        }
    }
    add.extend(situational(content, c).into_iter().map(String::from));
    for id in add {
        let def = content.thought(&id);
        c.thoughts.push(Thought { id, other: None, mood: def.mood, stacks: 1, expires: None });
    }
    for (id, other) in loot_thoughts {
        let def = content.thought(id);
        c.thoughts.push(Thought { id: def.id.clone(), other, mood: def.mood, stacks: 1, expires: None });
    }
    if let Some(v) = &c.vendetta {
        let def = content.thought(th::SEEKS_VENGEANCE);
        c.thoughts.push(Thought {
            id: def.id.clone(),
            other: Some(v.victim),
            mood: def.mood,
            stacks: 1,
            expires: None,
        });
    }
    c.mood = compute_mood(content, c);
}

pub fn compute_mood(content: &ContentDb, c: &Character) -> f32 {
    let sum: f32 = c.thoughts.iter().map(|t| Character::thought_mood(t, content.thought(&t.id).stack_mult)).sum();
    (content.balance.mood.baseline + sum).clamp(0.0, 100.0)
}

/// Human-readable label for a thought, with `{other}` filled in.
pub fn thought_label(world: &World, content: &ContentDb, t: &Thought) -> String {
    let def = content.thought(&t.id);
    let mut s = def.label.clone();
    if let Some(o) = t.other {
        s = s.replace("{other}", &world.name(o));
    }
    if t.stacks > 1 {
        s = format!("{s} (x{})", t.stacks);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate;

    #[test]
    fn hunger_lowers_mood_and_eating_fixes_it() {
        let content = ContentDb::builtin();
        let mut w = World::new(1);
        let id = generate::spawn_random(&mut w, &content, &generate::Spawn::adult(5));
        w.chars[id].needs.insert(Need::Food, 0.05);
        refresh(&mut w, &content, id);
        let hungry_mood = w.chars[id].mood;
        assert!(w.chars[id].thoughts.iter().any(|t| t.id == "starving"));
        w.chars[id].activity = Activity::Eat;
        update_needs(&mut w, &content, id);
        refresh(&mut w, &content, id);
        assert!(w.chars[id].mood > hungry_mood);
    }

    #[test]
    fn memory_thoughts_stack_and_expire() {
        let content = ContentDb::builtin();
        let mut w = World::new(1);
        let id = generate::spawn_random(&mut w, &content, &generate::Spawn::adult(5));
        w.add_thought(&content, id, th::FORCED_WRONG_SPEC, None);
        w.add_thought(&content, id, th::FORCED_WRONG_SPEC, None);
        let t = w.chars[id].thoughts.iter().find(|t| t.id == th::FORCED_WRONG_SPEC).unwrap();
        assert_eq!(t.stacks, 2);
        w.tick += 31 * 24;
        refresh(&mut w, &content, id);
        assert!(!w.chars[id].thoughts.iter().any(|t| t.id == th::FORCED_WRONG_SPEC));
    }
}
