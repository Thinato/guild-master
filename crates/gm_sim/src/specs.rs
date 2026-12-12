//! Combat specs: preferences, forced specs, respecs.

use crate::character::CharId;
use crate::content::{ContentDb, TraitFlag};
use crate::ids::{effect, thought as th};
use crate::rng::Rng;
use crate::stats::Stat;
use crate::world::{LogCategory, World};

/// Derive (preferred, hated) spec from traits and faith tags plus a little randomness.
pub fn derive_preference(
    content: &ContentDb,
    rng: &mut Rng,
    class: &str,
    traits: &[String],
    faith_tags: &[String],
) -> (Option<String>, Option<String>) {
    let bal = &content.balance.specs;
    let class = &content.classes[class];
    let mut scored: Vec<(f32, &str)> = class
        .specs
        .iter()
        .map(|s| {
            let mut score = rng.range_f(0.0, bal.random_weight);
            for t in traits.iter().filter_map(|t| content.traits.get(t)) {
                score += bal.trait_tag_weight
                    * s.tags
                        .iter()
                        .filter(|g| t.spec_affinity.contains(g))
                        .count() as f32;
                score -= bal.trait_tag_weight
                    * s.tags
                        .iter()
                        .filter(|g| t.spec_aversion.contains(g))
                        .count() as f32;
            }
            score += bal.god_tag_weight
                * s.tags.iter().filter(|g| faith_tags.contains(g)).count() as f32;
            (score, s.id.as_str())
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let preferred = scored.first().map(|s| s.1.to_string());
    let hated = scored
        .last()
        .filter(|s| scored.len() > 1 && s.0 < bal.hate_threshold)
        .map(|s| s.1.to_string());
    (preferred, hated)
}

/// Called when a character first reaches the spec unlock level.
pub fn on_spec_unlocked(world: &mut World, content: &ContentDb, who: CharId) {
    let c = &world.chars[who];
    let name = c.full_name();
    if world.auto_spec
        && c.spec.is_none()
        && let Some(pref) = c.preferred_spec.clone()
    {
        let _ = set_spec(world, content, who, &pref, false);
        return;
    }
    world.log(
        LogCategory::Level,
        true,
        vec![who],
        format!(
            "{name} reached level {} and is ready to choose a combat spec.",
            content.balance.specs.unlock_level
        ),
    );
}

/// Set a character's spec. Changing an existing spec costs gold when `charge` is set.
pub fn set_spec(
    world: &mut World,
    content: &ContentDb,
    who: CharId,
    spec: &str,
    charge: bool,
) -> Result<(), String> {
    let c = world.chars.get(who).ok_or("no such character")?;
    let class = &content.classes[&c.class];
    let spec_def = class
        .spec(spec)
        .ok_or_else(|| format!("{} has no spec '{spec}'", class.name))?;
    if c.level < content.balance.specs.unlock_level {
        return Err(format!(
            "{} must reach level {} first",
            c.name, content.balance.specs.unlock_level
        ));
    }
    if c.spec.as_deref() == Some(spec) {
        return Ok(());
    }
    let respec = c.spec.is_some();
    let cost = content.balance.specs.respec_gold_cost;
    if respec && charge {
        if world.gold < cost {
            return Err(format!("respec costs {cost} gold"));
        }
        world.gold -= cost;
    }
    let spec_name = spec_def.name.clone();
    let preferred = c.preferred_spec.as_deref() == Some(spec);
    let name = c.full_name();
    let stubborn = c
        .traits
        .iter()
        .any(|t| content.trait_has_flag(t, TraitFlag::NeverAcceptsSpec));

    world.chars[who].spec = Some(spec.to_string());
    if preferred {
        world.chars[who]
            .effects
            .retain(|e| e.id != effect::HALF_HEARTED);
        world.log(
            LogCategory::Level,
            false,
            vec![who],
            format!("{name} is now a {spec_name}, the spec they wanted."),
        );
    } else {
        // Adaptable or loyal characters accept faster; stubborn ones never fully do.
        let acceptance = world.stat(content, who, Stat::SpecAcceptance, None);
        let base_days = content.thought(th::FORCED_WRONG_SPEC).days;
        let days = (base_days * (1.0 - acceptance)).clamp(base_days * 0.2, base_days * 2.0);
        world.chars[who].spec_forced_count += 1;
        world.add_thought_for_days(content, who, th::FORCED_WRONG_SPEC, None, days);
        world.add_effect(content, who, effect::HALF_HEARTED, Some(days), 1.0);
        let extra = if stubborn {
            " They will never fully accept it."
        } else {
            ""
        };
        world.log(
            LogCategory::Mood,
            true,
            vec![who],
            format!("{name} was made a {spec_name} against their wishes.{extra}"),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{self, Spawn};

    fn setup() -> (ContentDb, World, CharId) {
        let content = ContentDb::builtin();
        let mut w = World::new(3);
        let id = generate::spawn_random(&mut w, &content, &Spawn::adult(12));
        (content, w, id)
    }

    #[test]
    fn preferred_spec_gives_calling_thought() {
        let (content, mut w, id) = setup();
        let pref = w.chars[id].preferred_spec.clone().unwrap();
        set_spec(&mut w, &content, id, &pref, true).unwrap();
        crate::mood::refresh(&mut w, &content, id);
        assert!(
            w.chars[id]
                .thoughts
                .iter()
                .any(|t| t.id == th::PLAYING_MY_CALLING)
        );
        assert!(!w.chars[id].has_effect(effect::HALF_HEARTED));
    }

    #[test]
    fn forced_spec_gives_debuff_and_respec_costs_gold() {
        let (content, mut w, id) = setup();
        let class = &content.classes[&w.chars[id].class];
        let pref = w.chars[id].preferred_spec.clone().unwrap();
        let other = class
            .specs
            .iter()
            .find(|s| s.id != pref)
            .unwrap()
            .id
            .clone();
        set_spec(&mut w, &content, id, &other, true).unwrap();
        assert!(w.chars[id].has_effect(effect::HALF_HEARTED));
        assert!(
            w.chars[id]
                .thoughts
                .iter()
                .any(|t| t.id == th::FORCED_WRONG_SPEC)
        );
        assert!(
            w.stat(&content, id, Stat::MistakeChance, None) > 0.0
                || w.chars[id].has_trait("steady_hands")
        );
        // Respec to preferred without gold fails, with gold succeeds and clears the debuff.
        w.gold = 0;
        assert!(set_spec(&mut w, &content, id, &pref, true).is_err());
        w.gold = 1000;
        set_spec(&mut w, &content, id, &pref, true).unwrap();
        assert_eq!(w.gold, 1000 - content.balance.specs.respec_gold_cost);
        assert!(!w.chars[id].has_effect(effect::HALF_HEARTED));
    }

    #[test]
    fn traits_bias_preference() {
        let content = ContentDb::builtin();
        let mut rng = Rng::new(9);
        let traits = vec!["hothead".to_string()];
        let mut aggressive = 0;
        for _ in 0..100 {
            let (p, _) = derive_preference(&content, &mut rng, "warrior", &traits, &[]);
            if p.as_deref() == Some("berserker") {
                aggressive += 1;
            }
        }
        assert!(
            aggressive > 80,
            "hotheads should prefer the aggressive spec ({aggressive}/100)"
        );
    }
}
