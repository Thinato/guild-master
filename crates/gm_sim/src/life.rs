//! Families and the life cycle: aging, romance, births, coming of age, death and grief.

use crate::calendar::age_years;
use crate::character::{CharId, LifeStatus};
use crate::content::{ContentDb, RelKind};
use crate::generate::{self, Spawn};
use crate::ids::thought as th;
use crate::relations::{self, add_kin, has_kind, opinion};
use crate::world::{LogCategory, World};

pub fn age(world: &World, content: &ContentDb, who: CharId) -> u32 {
    age_years(&content.balance.calendar, world.chars[who].birth_day, world.day())
}

/// Daily life-cycle step.
pub fn daily(world: &mut World, content: &ContentDb) {
    let life = &content.balance.life;
    relations::daily_drift(world, content);

    // Children come of age and join the guild.
    for id in world.ids_where(|c| c.status == LifeStatus::Child) {
        if age(world, content, id) >= life.adult_age {
            world.chars[id].status = LifeStatus::Active;
            world.add_thought(content, id, th::CAME_OF_AGE, None);
            let c = &world.chars[id];
            let text = format!(
                "{} has come of age and joins the guild as a level {} {}.",
                c.full_name(),
                c.level,
                content.classes[&c.class].name
            );
            world.log(LogCategory::Family, true, vec![id], text);
        }
    }

    // Old age and accidents.
    for id in world.ids_where(|c| c.is_alive()) {
        let a = age(world, content, id);
        let mut p = life.accident_death_chance_per_day;
        if a >= life.old_age_start {
            p += life.old_age_death_base * life.old_age_death_growth.powi((a - life.old_age_start) as i32);
        }
        if world.rng.chance(p) {
            let cause = if a >= life.old_age_start { "old age" } else { "a sudden illness" };
            kill(world, content, id, cause, None, None);
        }
    }

    romance(world, content);
    births(world, content);
    applicants(world, content);
}

fn romance(world: &mut World, content: &ContentDb) {
    let bal = &content.balance.social;
    let singles = world.ids_where(|c| c.is_active());
    for (i, &a) in singles.iter().enumerate() {
        for &b in &singles[i + 1..] {
            if relations::partner(world, a).is_some() || relations::partner(world, b).is_some() {
                continue;
            }
            let kin = relations::kin(world, a).iter().any(|(x, _)| *x == b);
            if kin || opinion(world, a, b) < bal.romance_threshold || opinion(world, b, a) < bal.romance_threshold {
                continue;
            }
            if world.rng.chance(bal.romance_chance_per_day) {
                add_kin(world, content, a, b, RelKind::Partner);
                world.add_thought(content, a, th::NEW_PARTNER, Some(b));
                world.add_thought(content, b, th::NEW_PARTNER, Some(a));
                let text =
                    format!("{} and {} are now partners.", world.chars[a].full_name(), world.chars[b].full_name());
                world.log(LogCategory::Family, true, vec![a, b], text);
            }
        }
    }
}

fn children_of(world: &World, a: CharId) -> usize {
    relations::kin(world, a).iter().filter(|(_, k)| *k == RelKind::Child).count()
}

fn births(world: &mut World, content: &ContentDb) {
    let life = &content.balance.life;
    for a in world.active_ids() {
        let Some(b) = relations::partner(world, a) else { continue };
        if a > b || !world.chars[b].is_active() {
            continue; // each couple once
        }
        let fertile = |id| (life.fertile_min..=life.fertile_max).contains(&age(world, content, id));
        if !fertile(a) || !fertile(b) || children_of(world, a) >= life.max_children {
            continue;
        }
        if world.rng.chance(life.birth_chance_per_day) {
            let child = spawn_child(world, content, a, b);
            world.add_thought(content, a, th::NEW_CHILD, Some(child));
            world.add_thought(content, b, th::NEW_CHILD, Some(child));
            crate::faith::deed(world, content, a, crate::content::Deed::Children, 1.0);
            crate::faith::deed(world, content, b, crate::content::Deed::Children, 1.0);
            let text = format!(
                "{} and {} welcome a child, {}, into the nursery.",
                world.chars[a].name,
                world.chars[b].name,
                world.chars[child].full_name()
            );
            world.log(LogCategory::Family, true, vec![a, b, child], text);
        }
    }
}

/// A newborn: family name, some traits, maybe class and god from a parent.
pub fn spawn_child(world: &mut World, content: &ContentDb, a: CharId, b: CharId) -> CharId {
    let life = &content.balance.life;
    let family_parent = if world.rng.chance(0.5) { a } else { b };
    let class = if world.rng.chance(life.class_inherit_chance) {
        Some(world.chars[if world.rng.chance(0.5) { a } else { b }].class.clone())
    } else {
        None
    };
    let spawn = Spawn {
        level_range: (1, 1),
        age_range: (0, 0),
        family_name: Some(world.chars[family_parent].family_name.clone()),
        class,
        status: LifeStatus::Child,
    };
    let child = generate::spawn_random(world, content, &spawn);
    world.chars[child].birth_day = world.day();
    // Inherit traits.
    let parent_traits: Vec<String> = [a, b].iter().flat_map(|p| world.chars[*p].traits.clone()).collect();
    for t in parent_traits {
        if world.rng.chance(life.trait_inherit_chance) && !world.chars[child].has_trait(&t) {
            let conflicts = &content.traits[&t].conflicts;
            let c = &mut world.chars[child];
            c.traits.retain(|x| !conflicts.contains(x));
            if c.traits.len() >= 3 {
                c.traits.remove(0);
            }
            c.traits.push(t);
        }
    }
    world.chars[child].parents = vec![a, b];
    add_kin(world, content, a, child, RelKind::Child);
    add_kin(world, content, b, child, RelKind::Child);
    for sib in
        relations::kin(world, a).into_iter().filter(|(_, k)| *k == RelKind::Child).map(|(s, _)| s).collect::<Vec<_>>()
    {
        if sib != child {
            add_kin(world, content, child, sib, RelKind::Sibling);
        }
    }
    let god_parent = if world.rng.chance(0.5) { a } else { b };
    world.chars[child].god = world.chars[god_parent].god.clone();
    child
}

/// Spawn a sibling of an existing member (shared family name, sibling link).
pub fn spawn_sibling(world: &mut World, content: &ContentDb, of: CharId, level_range: (u32, u32)) -> CharId {
    let spawn = Spawn { level_range, family_name: Some(world.chars[of].family_name.clone()), ..Spawn::adult(1) };
    let sib = generate::spawn_random(world, content, &spawn);
    add_kin(world, content, of, sib, RelKind::Sibling);
    for other in relations::kin(world, of)
        .into_iter()
        .filter(|(_, k)| *k == RelKind::Sibling)
        .map(|(s, _)| s)
        .collect::<Vec<_>>()
    {
        if other != sib {
            add_kin(world, content, sib, other, RelKind::Sibling);
        }
    }
    if world.rng.chance(0.6)
        && let Some(god) = world.chars[of].god.clone()
    {
        world.chars[sib].god = Some(god);
    }
    sib
}

/// Placeholder recruitment until the storyteller sends applicants (M7 replaces this).
fn applicants(world: &mut World, content: &ContentDb) {
    let life = &content.balance.life;
    if world.active_ids().len() >= life.guild_target_size || !world.rng.chance(life.applicant_chance_per_day) {
        return;
    }
    recruit_applicant(world, content);
}

/// An applicant joins; sometimes they are related to a current member.
pub fn recruit_applicant(world: &mut World, content: &ContentDb) -> CharId {
    let life = &content.balance.life;
    let members = world.active_ids();
    let avg = members.iter().map(|&m| world.chars[m].level).sum::<u32>() / members.len().max(1) as u32;
    let lr = (avg.saturating_sub(4).max(1), avg.max(2));
    let (id, text) = if !members.is_empty() && world.rng.chance(life.applicant_relative_chance) {
        let of = members[world.rng.index(members.len())];
        let id = spawn_sibling(world, content, of, lr);
        let text =
            format!("{} applies to join: the sibling of {}.", world.chars[id].full_name(), world.chars[of].full_name());
        (id, text)
    } else {
        let id = generate::spawn_random(world, content, &Spawn { level_range: lr, ..Spawn::adult(1) });
        (id, format!("{} applies to join the guild and is accepted.", world.chars[id].full_name()))
    };
    world.log(LogCategory::Social, true, vec![id], text);
    id
}

/// The grief thought someone feels for the dead, by their closest tie.
fn grief_thought(world: &World, mourner: CharId, dead: CharId) -> Option<&'static str> {
    let order = [
        (RelKind::Child, th::CHILD_DIED),
        (RelKind::Partner, th::PARTNER_DIED),
        (RelKind::Sibling, th::SIBLING_DIED),
        (RelKind::Parent, th::PARENT_DIED),
        (RelKind::Friend, th::FRIEND_DIED),
        (RelKind::Rival, th::RIVAL_DIED),
    ];
    for (kind, thought) in order {
        if has_kind(world, mourner, dead, kind) {
            return Some(thought);
        }
    }
    world.chars[mourner].is_active().then_some(th::GUILDMATE_DIED)
}

/// Permadeath. The dead stay in the world (memorial) and everyone close grieves.
/// `killer` names the boss or faction responsible, for vengeance.
/// `body_in` names the dungeon where the body (and its gear) was left, if not brought home.
pub fn kill(
    world: &mut World,
    content: &ContentDb,
    who: CharId,
    cause: &str,
    killer: Option<&str>,
    body_in: Option<&str>,
) {
    if !world.chars[who].is_alive() {
        return;
    }
    let day = world.day();
    world.chars[who].status = LifeStatus::Dead { day, cause: cause.to_string() };
    world.chars[who].died_to = killer.map(String::from);
    let mut mourners: Vec<(CharId, &str)> = Vec::new();
    for m in world.ids_where(|c| c.is_alive()) {
        if let Some(t) = grief_thought(world, m, who) {
            world.add_thought(content, m, t, Some(who));
            if let Some(k) = killer
                && matches!(t, th::CHILD_DIED | th::PARTNER_DIED | th::SIBLING_DIED | th::PARENT_DIED)
            {
                world.chars[m].vendetta = Some(crate::character::Vendetta { enemy: k.to_string(), victim: who });
            }
            let tie = match t {
                th::CHILD_DIED => "parent",
                th::PARTNER_DIED => "partner",
                th::SIBLING_DIED => "sibling",
                th::PARENT_DIED => "child",
                th::FRIEND_DIED => "friend",
                _ => continue,
            };
            mourners.push((m, tie));
        }
    }
    let c = &world.chars[who];
    let mut text = format!("{} has died ({cause}) at age {}.", c.full_name(), age(world, content, who));
    if !mourners.is_empty() {
        let names: Vec<String> = mourners.iter().map(|&(m, tie)| format!("{} ({tie})", world.chars[m].name)).collect();
        text.push_str(&format!(" Mourned by {}.", names.join(", ")));
    }
    let mourners: Vec<CharId> = mourners.into_iter().map(|(m, _)| m).collect();
    let mut chars = vec![who];
    chars.extend(mourners);
    world.log(LogCategory::Death, true, chars, text);
    crate::loot::on_death(world, content, who, body_in);
}

/// Hold a funeral: grief for this person softens and mourners get closure.
pub fn hold_funeral(world: &mut World, content: &ContentDb, dead: CharId) -> Result<(), String> {
    let c = world.chars.get(dead).ok_or("no such character")?;
    if !matches!(c.status, LifeStatus::Dead { .. }) {
        return Err(format!("{} is not dead", c.name));
    }
    if c.funeral_held {
        return Err(format!("{} already had a funeral", c.name));
    }
    world.chars[dead].funeral_held = true;
    let mult = content.balance.life.funeral_grief_mult;
    let mut attendees = Vec::new();
    for m in world.ids_where(|c| c.is_alive()) {
        let mut grieved = false;
        for t in world.chars[m].thoughts.iter_mut().filter(|t| t.other == Some(dead)) {
            t.mood *= mult;
            grieved = true;
        }
        if grieved {
            world.add_thought(content, m, th::ATTENDED_FUNERAL, Some(dead));
            crate::faith::deed(world, content, m, crate::content::Deed::Funeral, 1.0);
            attendees.push(m);
        }
    }
    let text = format!(
        "The guild held a funeral for {}. {} mourners said goodbye.",
        world.chars[dead].full_name(),
        attendees.len()
    );
    world.log(LogCategory::Death, false, vec![dead], text);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sibling_death_leaves_sibling_grieving_and_funeral_softens_it() {
        let content = ContentDb::builtin();
        let mut w = World::new(11);
        let a = generate::spawn_random(&mut w, &content, &Spawn::adult(10));
        let b = spawn_sibling(&mut w, &content, a, (8, 8));
        let other = generate::spawn_random(&mut w, &content, &Spawn::adult(10));
        kill(&mut w, &content, a, "the Furnace Wyrm", Some("ashmaw"), None);
        let grief = |w: &World, who, id: &str| {
            w.chars[who].thoughts.iter().find(|t| t.id == id && t.other == Some(a)).map(|t| t.mood)
        };
        let before = grief(&w, b, th::SIBLING_DIED).expect("sibling grieves");
        assert!(grief(&w, other, th::GUILDMATE_DIED).is_some());
        assert!(matches!(w.chars[a].status, LifeStatus::Dead { .. }));
        hold_funeral(&mut w, &content, a).unwrap();
        let after = grief(&w, b, th::SIBLING_DIED).unwrap();
        assert!(after > before, "funeral softens grief: {before} -> {after}");
        assert!(hold_funeral(&mut w, &content, a).is_err());
    }

    #[test]
    fn children_inherit_family_and_siblings_link() {
        let content = ContentDb::builtin();
        let mut w = World::new(12);
        let a = generate::spawn_random(&mut w, &content, &Spawn::adult(10));
        let b = generate::spawn_random(&mut w, &content, &Spawn::adult(10));
        add_kin(&mut w, &content, a, b, RelKind::Partner);
        let c1 = spawn_child(&mut w, &content, a, b);
        let c2 = spawn_child(&mut w, &content, a, b);
        assert_eq!(w.chars[c1].status, LifeStatus::Child);
        assert!(has_kind(&w, a, c1, RelKind::Child) && has_kind(&w, c1, b, RelKind::Parent));
        assert!(has_kind(&w, c2, c1, RelKind::Sibling));
        let fam = &w.chars[c1].family_name;
        assert!(fam == &w.chars[a].family_name || fam == &w.chars[b].family_name);
    }
}
