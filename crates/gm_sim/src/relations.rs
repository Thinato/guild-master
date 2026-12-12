//! The relationship graph: directed opinions, kinship, friendships, rivalries, party chemistry.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::character::CharId;
use crate::content::{ContentDb, RelKind};
use crate::ids::thought as th;
use crate::world::{LogCategory, World};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Relation {
    /// How `a` feels about `b`, -100..100.
    pub opinion: f32,
    /// Hidden personal compatibility, -1..1, symmetric.
    pub chemistry: f32,
    /// What `b` is to `a`.
    pub kinds: BTreeSet<RelKind>,
    /// Expeditions survived together.
    pub runs_together: u32,
}

pub type Graph = BTreeMap<CharId, BTreeMap<CharId, Relation>>;

pub fn inverse(kind: RelKind) -> RelKind {
    match kind {
        RelKind::Parent => RelKind::Child,
        RelKind::Child => RelKind::Parent,
        RelKind::Mentor => RelKind::Student,
        RelKind::Student => RelKind::Mentor,
        k => k,
    }
}

pub fn get(world: &World, a: CharId, b: CharId) -> Option<&Relation> {
    world.relations.get(&a).and_then(|m| m.get(&b))
}

pub fn opinion(world: &World, a: CharId, b: CharId) -> f32 {
    get(world, a, b).map(|r| r.opinion).unwrap_or(0.0)
}

pub fn has_kind(world: &World, a: CharId, b: CharId, kind: RelKind) -> bool {
    get(world, a, b).is_some_and(|r| r.kinds.contains(&kind))
}

/// Get or create the edge (a, b); chemistry is rolled once per pair and mirrored.
pub fn edge(world: &mut World, a: CharId, b: CharId) -> &mut Relation {
    let exists = world.relations.get(&a).is_some_and(|m| m.contains_key(&b));
    if !exists {
        let chem = match get(world, b, a) {
            Some(r) => r.chemistry,
            None => world.rng.range_f(-1.0, 1.0),
        };
        world.relations.entry(a).or_default().insert(b, Relation { chemistry: chem, ..Default::default() });
    }
    world.relations.get_mut(&a).unwrap().get_mut(&b).unwrap()
}

/// Link `b` as `kind` of `a` (and the inverse on the other edge), seeding kin opinions.
pub fn add_kin(world: &mut World, content: &ContentDb, a: CharId, b: CharId, kind: RelKind) {
    let base = |k: RelKind| content.balance.social.kin_base.get(&k).copied().unwrap_or(0.0);
    let e = edge(world, a, b);
    e.kinds.insert(kind);
    e.opinion = e.opinion.max(base(kind));
    let e = edge(world, b, a);
    e.kinds.insert(inverse(kind));
    e.opinion = e.opinion.max(base(inverse(kind)));
}

/// Kin of `a` with their relation kind (what they are to `a`).
pub fn kin(world: &World, a: CharId) -> Vec<(CharId, RelKind)> {
    let mut out = Vec::new();
    if let Some(m) = world.relations.get(&a) {
        for (b, r) in m {
            for k in &r.kinds {
                if matches!(k, RelKind::Parent | RelKind::Child | RelKind::Sibling | RelKind::Partner) {
                    out.push((*b, *k));
                }
            }
        }
    }
    out
}

pub fn partner(world: &World, a: CharId) -> Option<CharId> {
    kin(world, a).into_iter().find(|(_, k)| *k == RelKind::Partner).map(|(b, _)| b)
}

/// Change how `a` feels about `b`, forming or breaking friendships and rivalries.
pub fn change_opinion(world: &mut World, content: &ContentDb, a: CharId, b: CharId, delta: f32) {
    let bal = &content.balance.social;
    let e = edge(world, a, b);
    e.opinion = (e.opinion + delta).clamp(-100.0, 100.0);
    let (op, is_friend, is_rival) = (e.opinion, e.kinds.contains(&RelKind::Friend), e.kinds.contains(&RelKind::Rival));
    if !is_friend && op >= bal.friend_threshold {
        e.kinds.insert(RelKind::Friend);
        world.add_thought(content, a, th::NEW_FRIEND, Some(b));
        let text = format!("{} now counts {} as a friend.", world.name(a), world.name(b));
        world.log(LogCategory::Social, false, vec![a, b], text);
    } else if is_friend && op < bal.friend_threshold - bal.hysteresis {
        e.kinds.remove(&RelKind::Friend);
    }
    let e = edge(world, a, b);
    if !is_rival && op <= bal.rival_threshold {
        e.kinds.insert(RelKind::Rival);
        world.add_thought(content, a, th::NEW_RIVAL, Some(b));
        let text = format!("{} can't stand {} anymore.", world.name(a), world.name(b));
        world.log(LogCategory::Social, false, vec![a, b], text);
    } else if is_rival && op > bal.rival_threshold + bal.hysteresis {
        e.kinds.remove(&RelKind::Rival);
    }
}

/// Opinions drift slowly toward their base (kin base, or 0 for everyone else).
pub fn daily_drift(world: &mut World, content: &ContentDb) {
    let bal = &content.balance.social;
    for m in world.relations.values_mut() {
        for r in m.values_mut() {
            let base = r.kinds.iter().filter_map(|k| bal.kin_base.get(k)).copied().fold(0.0, f32::max);
            let d = base - r.opinion;
            r.opinion += d.clamp(-bal.drift_per_day, bal.drift_per_day);
        }
    }
}

/// Average pairwise opinion in a party, scaled to -1..1. 0 for parties of one.
pub fn cohesion(world: &World, party: &[CharId]) -> f32 {
    let mut sum = 0.0;
    let mut n = 0;
    for &a in party {
        for &b in party {
            if a != b {
                sum += opinion(world, a, b);
                n += 1;
            }
        }
    }
    if n == 0 { 0.0 } else { sum / n as f32 / 100.0 }
}

/// When a roster is set: "Grouped with X, my favorite partner" / "Stuck with Y again".
pub fn apply_party_thoughts(world: &mut World, content: &ContentDb, party: &[CharId]) {
    let bal = &content.balance.social;
    for &a in party {
        let others = party.iter().copied().filter(|&b| b != a);
        let best = others.clone().max_by(|x, y| opinion(world, a, *x).total_cmp(&opinion(world, a, *y)));
        let worst = others.min_by(|x, y| opinion(world, a, *x).total_cmp(&opinion(world, a, *y)));
        if let Some(b) = best.filter(|b| opinion(world, a, *b) >= bal.favorite_partner_min) {
            world.add_thought(content, a, th::GROUPED_WITH_FAVORITE, Some(b));
        }
        if let Some(b) = worst.filter(|b| opinion(world, a, *b) <= bal.avoid_partner_max) {
            world.add_thought(content, a, th::STUCK_WITH, Some(b));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{self, Spawn};

    fn two() -> (ContentDb, World, CharId, CharId) {
        let content = ContentDb::builtin();
        let mut w = World::new(5);
        let a = generate::spawn_random(&mut w, &content, &Spawn::adult(5));
        let b = generate::spawn_random(&mut w, &content, &Spawn::adult(5));
        (content, w, a, b)
    }

    #[test]
    fn kinship_is_mirrored_with_base_opinion() {
        let (content, mut w, a, b) = two();
        add_kin(&mut w, &content, a, b, RelKind::Parent);
        assert!(has_kind(&w, a, b, RelKind::Parent));
        assert!(has_kind(&w, b, a, RelKind::Child));
        assert!(opinion(&w, b, a) >= 35.0);
        assert_eq!(get(&w, a, b).unwrap().chemistry, get(&w, b, a).unwrap().chemistry);
    }

    #[test]
    fn friendship_and_rivalry_form_at_thresholds() {
        let (content, mut w, a, b) = two();
        change_opinion(&mut w, &content, a, b, 45.0);
        assert!(has_kind(&w, a, b, RelKind::Friend));
        change_opinion(&mut w, &content, a, b, -100.0);
        assert!(!has_kind(&w, a, b, RelKind::Friend));
        assert!(has_kind(&w, a, b, RelKind::Rival));
    }

    #[test]
    fn party_thoughts_and_cohesion() {
        let (content, mut w, a, b) = two();
        let c = generate::spawn_random(&mut w, &content, &Spawn::adult(5));
        change_opinion(&mut w, &content, a, b, 50.0);
        change_opinion(&mut w, &content, a, c, -30.0);
        apply_party_thoughts(&mut w, &content, &[a, b, c]);
        let t: Vec<&str> = w.chars[a].thoughts.iter().map(|t| t.id.as_str()).collect();
        assert!(t.contains(&th::GROUPED_WITH_FAVORITE) && t.contains(&th::STUCK_WITH), "{t:?}");
        assert!(cohesion(&w, &[a, b]) > cohesion(&w, &[a, c]));
    }
}
