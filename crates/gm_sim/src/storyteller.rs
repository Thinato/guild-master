//! The storyteller paces world events from the guild's wealth, strength and recent losses;
//! rival guilds race for realm firsts; mental breaks turn bad moods into stories.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::character::{CharId, LifeStatus};
use crate::content::{Activity, ContentDb, Deed, EventKind};
use crate::ids::thought as th;
use crate::relations::{self, opinion};
use crate::stats::Stat;
use crate::world::{LogCategory, World};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StoryState {
    pub storyteller: String,
    pub next_event_day: i64,
    pub calm_until: i64,
    pub cooldowns: BTreeMap<String, i64>,
    pub fired: Vec<(i64, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rival {
    pub id: String,
    pub name: String,
    pub patron: String,
    pub members: u32,
    pub strength: f32,
    pub growth: f32,
}

pub fn init(world: &mut World, content: &ContentDb, storyteller: &str) -> Result<(), String> {
    if !content.storytellers.contains_key(storyteller) {
        return Err(format!("unknown storyteller {storyteller}"));
    }
    world.story = StoryState { storyteller: storyteller.to_string(), next_event_day: 2, ..Default::default() };
    world.rivals = content
        .rivals
        .values()
        .map(|r| Rival {
            id: r.id.clone(),
            name: r.name.clone(),
            patron: r.patron.clone(),
            members: r.members,
            strength: r.strength,
            growth: r.growth,
        })
        .collect();
    update_worship(world);
    Ok(())
}

fn update_worship(world: &mut World) {
    world.npc_worship.clear();
    for r in &world.rivals {
        *world.npc_worship.entry(r.patron.clone()).or_default() += r.members as f32;
    }
}

/// Wealth for pacing: gold plus the worth of all gear.
pub fn wealth(world: &World, content: &ContentDb) -> f32 {
    world.gold.max(0) as f32 + world.items.values().map(|i| crate::items::score(content, i) * 5.0).sum::<f32>()
}

pub fn threat_budget(world: &mut World, content: &ContentDb) -> f32 {
    let def = &content.storytellers[&world.story.storyteller];
    let today = world.day();
    let losses = world
        .chars
        .values()
        .filter(|c| matches!(c.status, LifeStatus::Dead { day, .. } if today - day <= content.balance.story.recent_loss_days))
        .count() as f32;
    let base =
        def.threat_base + def.threat_per_day * today as f32 + def.wealth_weight * wealth(world, content) / 1000.0;
    let r = def.randomness;
    (base * world.rng.range_f(1.0 - r, 1.0 + r) - def.loss_relief * losses).max(0.5)
}

pub fn daily(world: &mut World, content: &ContentDb) {
    rivals_daily(world, content);
    let today = world.day();
    if today < world.story.next_event_day || today < world.story.calm_until {
        return;
    }
    let def = content.storytellers[&world.story.storyteller].clone();
    let budget = threat_budget(world, content);
    if let Some(event) = pick_event(world, content, budget) {
        let e = content.events[&event].clone();
        if run_event(world, content, e.kind) {
            world.story.cooldowns.insert(event.clone(), today + e.cooldown_days);
            world.story.fired.push((today, event));
            if e.cost >= def.major_cost {
                world.story.calm_until = today + def.calm_days;
            }
        }
    }
    world.story.next_event_day = today + world.rng.range_i(def.gap_days.0, def.gap_days.1);
}

fn pick_event(world: &mut World, content: &ContentDb, budget: f32) -> Option<String> {
    let def = &content.storytellers[&world.story.storyteller];
    let today = world.day();
    let size = world.active_ids().len();
    let understaffed = size < content.balance.story.guild_target_size;
    let full = size >= content.balance.story.max_guild_size;
    let mut ids = Vec::new();
    let mut weights = Vec::new();
    for e in content.events.values() {
        if e.cost > budget
            || world.story.cooldowns.get(&e.id).is_some_and(|&d| d > today)
            || (full && e.kind == EventKind::Applicant)
        {
            continue;
        }
        let mut w = e.weight * def.weights.get(&e.category).copied().unwrap_or(1.0);
        if e.kind == EventKind::Applicant && understaffed {
            w *= content.balance.story.understaffed_applicant_mult;
        }
        ids.push(e.id.clone());
        weights.push(w);
    }
    world.rng.weighted(&weights).map(|i| ids[i].clone())
}

fn home_members(world: &World, content: &ContentDb) -> Vec<CharId> {
    world
        .active_ids()
        .into_iter()
        .filter(|&c| world.chars[c].activity != Activity::Expedition && !crate::injury::is_laid_up(world, content, c))
        .collect()
}

/// Run one event. Returns false if it could not happen (nobody suitable).
pub fn run_event(world: &mut World, content: &ContentDb, kind: EventKind) -> bool {
    let sb = &content.balance.story;
    let members = world.active_ids();
    match kind {
        EventKind::Applicant => {
            let id = crate::life::recruit_applicant(world, content);
            crate::items::starter_kit(world, content, id);
        }
        EventKind::Proposal => {
            let mut best: Option<(f32, CharId, CharId)> = None;
            for (i, &a) in members.iter().enumerate() {
                for &b in &members[i + 1..] {
                    let related = relations::kin(world, a).iter().any(|(k, _)| *k == b);
                    if related || relations::partner(world, a).is_some() || relations::partner(world, b).is_some() {
                        continue;
                    }
                    let score = opinion(world, a, b).min(opinion(world, b, a));
                    if score >= 15.0 && best.is_none_or(|(s, _, _)| score > s) {
                        best = Some((score, a, b));
                    }
                }
            }
            let Some((_, a, b)) = best else { return false };
            relations::add_kin(world, content, a, b, crate::content::RelKind::Partner);
            world.add_thought(content, a, th::NEW_PARTNER, Some(b));
            world.add_thought(content, b, th::NEW_PARTNER, Some(a));
            let text = format!(
                "{} proposed to {} in the training yard. They said yes.",
                world.chars[a].full_name(),
                world.chars[b].full_name()
            );
            world.log(LogCategory::Family, true, vec![a, b], text);
        }
        EventKind::Feud => {
            let mut worst: Option<(f32, CharId, CharId)> = None;
            for &a in &members {
                for &b in &members {
                    if a != b && worst.is_none_or(|(s, _, _)| opinion(world, a, b) < s) {
                        worst = Some((opinion(world, a, b), a, b));
                    }
                }
            }
            let Some((op, a, b)) = worst.filter(|(op, _, _)| *op < 10.0) else { return false };
            let text = format!("An old grudge between {} and {} boils over.", world.chars[a].name, world.chars[b].name);
            world.log(LogCategory::Social, true, vec![a, b], text);
            relations::change_opinion(world, content, a, b, -10.0);
            relations::change_opinion(world, content, b, a, -10.0);
            if op < content.balance.social.duel_opinion_threshold {
                crate::social::duel(world, content, a, b);
            } else {
                crate::social::interact(world, content, a, b);
            }
        }
        EventKind::Poach => {
            if world.rivals.is_empty() || members.is_empty() {
                return false;
            }
            let star = members
                .iter()
                .copied()
                .max_by_key(|&c| world.chars[c].level * 10 + world.chars[c].renown * 20)
                .expect("members");
            let ri = world.rng.index(world.rivals.len());
            let rival = world.rivals[ri].name.clone();
            let mood = world.chars[star].mood;
            let quit = (1.0 + world.stat(content, star, Stat::QuitChance, None)).max(0.0);
            let p = sb.poach_base_chance * quit * if mood < 45.0 { 1.6 } else { 0.6 };
            let name = world.chars[star].full_name();
            if world.rng.chance(p) {
                let day = world.day();
                world.chars[star].status = LifeStatus::Departed { day, reason: format!("joined {rival}") };
                world.rivals[ri].members += 1;
                world.rivals[ri].strength += world.chars[star].level as f32 * 0.05;
                for o in world.active_ids() {
                    world.add_thought(content, o, th::LEFT_FOR_RIVAL, Some(star));
                }
                world.log(
                    LogCategory::Social,
                    true,
                    vec![star],
                    format!("{rival} poached {name}. They took their gear with them."),
                );
                update_worship(world);
            } else {
                world.log(
                    LogCategory::Social,
                    true,
                    vec![star],
                    format!("{rival} tried to poach {name}, who turned them down."),
                );
            }
        }
        EventKind::Festival => {
            for &c in &members {
                world.add_thought(content, c, th::FESTIVAL, None);
            }
            world.log(
                LogCategory::Story,
                true,
                vec![],
                "A harvest festival opens in the capital. The guild takes a night off.".into(),
            );
        }
        EventKind::Plague => {
            let n = world.rng.range_i(sb.plague_victims.0 as i64, sb.plague_victims.1 as i64) as usize;
            let mut pool = members.clone();
            world.rng.shuffle(&mut pool);
            world.log(LogCategory::Story, true, vec![], "A coughing sickness spreads through the city.".into());
            for &c in pool.iter().take(n) {
                crate::injury::injure(world, content, c, "fever", "the city plague");
            }
        }
        EventKind::WorldBoss => {
            let mut best = members.clone();
            best.sort_by_key(|&c| std::cmp::Reverse(world.chars[c].level));
            best.truncate(5);
            if best.is_empty() {
                return false;
            }
            world.log(
                LogCategory::Story,
                true,
                best.clone(),
                "A world boss wakes in the hills. Half the realm turns up; your best join the scrum.".into(),
            );
            for &c in &best {
                let xp =
                    crate::levels::kill_xp(&content.balance.levels, world.chars[c].level, sb.world_boss_level, true)
                        * 0.5;
                crate::levels::grant_xp(world, content, c, xp);
                if world.rng.chance(0.15) {
                    crate::injury::injure_random(world, content, c, "the world boss scrum");
                }
            }
            world.gold += 100;
        }
        EventKind::Prophet => {
            let faithful: Vec<CharId> = members.iter().copied().filter(|&c| world.chars[c].god.is_some()).collect();
            let Some(&target) =
                faithful.iter().min_by(|a, b| world.chars[**a].favor.total_cmp(&world.chars[**b].favor))
            else {
                return false;
            };
            let gods: Vec<String> =
                content.gods.keys().filter(|g| Some(*g) != world.chars[target].god.as_ref()).cloned().collect();
            let god = gods[world.rng.index(gods.len())].clone();
            let gname = &content.gods[&god].name;
            let tname = world.chars[target].full_name();
            world.log(
                LogCategory::Faith,
                true,
                vec![target],
                format!("A prophet of {gname} preaches at the hall gates and singles out {tname}."),
            );
            let p = sb.prophet_convert_chance * if world.chars[target].favor < 0.0 { 2.0 } else { 1.0 };
            if world.rng.chance(p) {
                world.chars[target].god = Some(god.clone());
                world.chars[target].favor = content.balance.faith.converted_favor;
                world.add_thought(content, target, th::CONVERTED, None);
                world.log(LogCategory::Faith, true, vec![target], format!("{tname} converts to {gname}."));
            }
            // Zealots of other gods take it badly.
            for &z in &members {
                if z != target && crate::faith::friction(world, content, z, target) > 0.0 {
                    world.add_thought(content, z, th::FAITH_CLASH, Some(target));
                }
            }
        }
        EventKind::Miracle => {
            let faithful: Vec<CharId> = members
                .iter()
                .copied()
                .filter(|&c| world.chars[c].god.is_some() && world.chars[c].favor > 0.0)
                .collect();
            let Some(&c) = world.rng.pick(&faithful) else { return false };
            let god = world.chars[c].god.clone().expect("faithful");
            let effect = world.rng.pick(&content.gods[&god].blessings).cloned().expect("validated");
            world.add_effect(content, c, &effect, None, 1.0);
            world.add_thought(content, c, th::BLESSED, None);
            let text = format!(
                "A miracle: {} touches {} ({}).",
                content.gods[&god].name,
                world.chars[c].full_name(),
                content.effects[&effect].name
            );
            world.log(LogCategory::Faith, true, vec![c], text);
        }
        EventKind::Caravan => caravan(world, content),
        EventKind::Shortage => {
            let stocked: Vec<String> =
                world.stockpile.iter().filter(|(_, n)| **n > 0).map(|(m, _)| m.clone()).collect();
            let Some(m) = world.rng.pick(&stocked).cloned() else { return false };
            let n = world.stockpile[&m];
            let lost = ((n as f32) * sb.shortage_loss).ceil() as u32;
            *world.stockpile.get_mut(&m).expect("stocked") -= lost;
            let text = format!(
                "A shortage in the city: the guild had to give up {lost} {}.",
                content.materials[&m].name.to_lowercase()
            );
            world.log(LogCategory::Economy, true, vec![], text);
        }
        EventKind::PriceCrash => {
            let loss = world.gold / 10;
            world.gold -= loss;
            world.log(
                LogCategory::Economy,
                true,
                vec![],
                format!("Prices crash. The guild's savings lose {loss} gold in value."),
            );
        }
        EventKind::Fire => {
            for v in world.stockpile.values_mut() {
                *v -= ((*v as f32) * sb.fire_stock_loss).floor() as u32;
            }
            let home = home_members(world, content);
            if let Some(&c) = world.rng.pick(&home) {
                crate::injury::injure(world, content, c, "smoke_lungs", "fighting the fire");
            }
            for &c in &members {
                world.add_thought(content, c, th::HALL_FIRE, None);
            }
            world.log(LogCategory::Story, true, vec![], "Fire in the hall! The stockpile is partly lost.".into());
        }
        EventKind::Theft => {
            let lost = (world.gold.max(0) as f32 * sb.theft_gold_fraction) as i64;
            if lost <= 0 {
                return false;
            }
            world.gold -= lost;
            for &c in &members {
                world.add_thought(content, c, th::ROBBED, None);
            }
            world.log(
                LogCategory::Story,
                true,
                vec![],
                format!("Thieves broke into the vault and made off with {lost} gold."),
            );
        }
        EventKind::Incursion => {
            let mut defenders = home_members(world, content);
            defenders.truncate(5);
            if defenders.is_empty() {
                return false;
            }
            world.log(
                LogCategory::Story,
                true,
                defenders.clone(),
                "Monsters crawl up from the old mine shafts beneath the hall!".into(),
            );
            let mut b = crate::combat::Battle::new(
                world,
                content,
                "The hall's cellar",
                &defenders,
                &sb.incursion_enemies,
                &Default::default(),
            );
            b.run();
            let rep = crate::combat::resolve(world, content, &b, "the guild hall");
            if rep.outcome == Some(crate::combat::Outcome::Victory) {
                let alive: Vec<CharId> = defenders.iter().copied().filter(|&c| world.chars[c].is_alive()).collect();
                for c in alive {
                    world.add_thought(content, c, th::DEFENDED_HALL, None);
                }
            }
        }
    }
    true
}

/// Traders buy surplus (unused vault gear, gems) and sell basic ore.
fn caravan(world: &mut World, content: &ContentDb) {
    let sb = &content.balance.story;
    let mut earned = 0;
    let vault: Vec<crate::items::ItemId> =
        world.items.iter().filter(|(_, i)| i.owner.is_none()).map(|(id, _)| id).collect();
    let sell = ((vault.len() as f32) * sb.caravan_sell_fraction).ceil() as usize;
    for id in vault.into_iter().take(sell) {
        earned += (crate::items::score(content, &world.items[id]) * 2.0) as i64 + 5;
        world.items.remove(id);
    }
    if let Some(n) = world.stockpile.get_mut("rough_gem")
        && *n > 0
    {
        earned += *n as i64 * content.materials["rough_gem"].value;
        *n = 0;
    }
    world.gold += earned;
    let mut bought = Vec::new();
    for (m, n, price) in &sb.caravan_buys {
        let cost = *n as i64 * price;
        if world.gold >= cost + 200 {
            world.gold -= cost;
            *world.stockpile.entry(m.clone()).or_default() += n;
            bought.push(format!("{n} {}", content.materials[m].name.to_lowercase()));
        }
    }
    for c in world.active_ids() {
        crate::faith::deed(world, content, c, Deed::Trade, 0.5);
    }
    let mut text = format!("A trader caravan stops by. Sold surplus for {earned} gold.");
    if !bought.is_empty() {
        text.push_str(&format!(" Bought {}.", bought.join(", ")));
    }
    world.log(LogCategory::Economy, false, vec![], text);
}

fn rivals_daily(world: &mut World, content: &ContentDb) {
    let mut bosses: Vec<&crate::content::EnemyDef> = content.enemies.values().filter(|e| e.boss).collect();
    bosses.sort_by_key(|e| e.level);
    let sb = &content.balance.story;
    for i in 0..world.rivals.len() {
        world.rivals[i].strength += world.rivals[i].growth;
        for boss in &bosses {
            if world.realm_firsts.contains_key(&boss.id) {
                continue;
            }
            if world.rivals[i].strength >= boss.level as f32 + sb.rival_boss_margin
                && world.rng.chance(sb.rival_attempt_chance)
            {
                let day = world.day();
                let name = world.rivals[i].name.clone();
                world.realm_firsts.insert(boss.id.clone(), (name.clone(), day));
                for c in world.active_ids() {
                    world.add_thought(content, c, th::RIVAL_FIRST, None);
                }
                world.log(
                    LogCategory::Story,
                    true,
                    vec![],
                    format!("{name} claims the realm first kill on {}.", boss.name),
                );
            }
            break; // one boss at a time, in order
        }
    }
}

/// Called when the player's guild kills a boss.
pub fn on_boss_kill(world: &mut World, content: &ContentDb, boss: &str, party: &[CharId]) {
    if world.realm_firsts.contains_key(boss) {
        return;
    }
    let day = world.day();
    world.realm_firsts.insert(boss.to_string(), (world.guild_name.clone(), day));
    for &c in party {
        world.add_thought(content, c, th::REALM_FIRST, None);
    }
    let text = format!(
        "REALM FIRST! {} is the first guild in the realm to defeat {}.",
        world.guild_name, content.enemies[boss].name
    );
    world.log(LogCategory::Story, true, party.to_vec(), text);
}

/// Hourly: characters below a break threshold may snap.
pub fn mental_breaks(world: &mut World, content: &ContentDb) {
    let m = &content.balance.mood;
    let sb = &content.balance.story;
    let now = world.tick;
    let today = world.day();
    for id in world.active_ids() {
        let c = &world.chars[id];
        if c.activity == Activity::Sulking && now >= c.sulk_until {
            world.chars[id].activity = Activity::Leisure;
            world.add_thought(content, id, th::HAD_BREAKDOWN, None);
        }
        let c = &world.chars[id];
        if c.activity == Activity::Expedition
            || c.mood >= m.minor_break
            || today < c.last_break_day + sb.break_cooldown_days
        {
            continue;
        }
        if !world.rng.chance(m.break_chance_per_hour) {
            continue;
        }
        world.chars[id].last_break_day = today;
        let mood = world.chars[id].mood;
        let quit_p = (1.0 + world.stat(content, id, Stat::QuitChance, None)).clamp(0.0, 1.0);
        if mood < m.extreme_break && world.rng.chance(quit_p) {
            extreme_break(world, content, id);
        } else if mood < m.major_break {
            major_break(world, content, id);
        } else {
            let name = world.chars[id].full_name();
            world.chars[id].activity = Activity::Sulking;
            world.chars[id].sulk_until = now + sb.sulk_hours;
            world.log(
                LogCategory::Mood,
                true,
                vec![id],
                format!("{name} is sulking in the barracks and will skip raid night."),
            );
        }
    }
}

fn major_break(world: &mut World, content: &ContentDb, id: CharId) {
    let name = world.chars[id].full_name();
    let others: Vec<CharId> = world.active_ids().into_iter().filter(|&o| o != id).collect();
    let target = others.iter().copied().min_by(|a, b| opinion(world, id, *a).total_cmp(&opinion(world, id, *b)));
    if let Some(t) = target.filter(|&t| opinion(world, id, t) < -20.0) {
        world.log(LogCategory::Mood, true, vec![id, t], format!("{name} snaps and calls out {}.", world.chars[t].name));
        crate::social::duel(world, content, id, t);
        return;
    }
    // Loot tantrum: smash a piece of their own gear.
    let gear: Vec<crate::items::ItemId> = world.chars[id].equipment.values().copied().collect();
    if let Some(&item) = world.rng.pick(&gear) {
        world.items[item].durability = 0.0;
        let iname = crate::items::display_name(content, &world.items[item]);
        crate::items::add_history(world, content, item, format!("Smashed by {name} in a tantrum."));
        world.log(
            LogCategory::Mood,
            true,
            vec![id],
            format!("{name} throws a tantrum over loot and smashes their {iname}."),
        );
    } else {
        world.log(LogCategory::Mood, true, vec![id], format!("{name} throws a tantrum in the dining hall."));
    }
    for &o in &others {
        world.add_thought(content, o, th::WITNESSED_TANTRUM, Some(id));
    }
}

fn extreme_break(world: &mut World, content: &ContentDb, id: CharId) {
    let name = world.chars[id].full_name();
    let day = world.day();
    let defect = !world.rivals.is_empty() && world.rng.chance(content.balance.story.extreme_defect_chance);
    let reason = if defect {
        let ri = world.rng.index(world.rivals.len());
        world.rivals[ri].members += 1;
        let rname = world.rivals[ri].name.clone();
        world.log(
            LogCategory::Mood,
            true,
            vec![id],
            format!("{name} has had enough and defects to {rname}, taking their gear."),
        );
        update_worship(world);
        format!("defected to {rname}")
    } else {
        world.log(
            LogCategory::Mood,
            true,
            vec![id],
            format!("{name} has had enough and quits the guild, taking their gear."),
        );
        "quit".to_string()
    };
    world.chars[id].status = LifeStatus::Departed { day, reason };
    for o in world.active_ids() {
        world.add_thought(content, o, if defect { th::LEFT_FOR_RIVAL } else { th::LEFT_GUILD }, Some(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{NewGame, Sim};
    use std::sync::Arc;

    fn sim(storyteller: &str, seed: u64) -> Sim {
        let content = Arc::new(ContentDb::builtin());
        let mut s = Sim::new(content, &NewGame { seed, storyteller: storyteller.into(), ..Default::default() });
        s.world.auto_spec = true;
        s.world.auto_loot = true;
        s
    }

    #[test]
    fn storytellers_differ_in_pace() {
        let count = |st: &str| {
            let mut s = sim(st, 3);
            s.run_days(120);
            s.world.story.fired.len()
        };
        let (calm, steady) = (count("hearth_keeper"), count("chronicler"));
        assert!(calm < steady, "hearth-keeper {calm} vs chronicler {steady}");
        assert!(calm > 0);
    }

    #[test]
    fn every_event_kind_runs() {
        let mut s = sim("trickster", 5);
        s.world.gold = 2000;
        s.world.stockpile.insert("iron_ore".into(), 20);
        let kinds: Vec<EventKind> = s.content.events.values().map(|e| e.kind).collect();
        for k in kinds {
            let c = s.content.clone();
            run_event(&mut s.world, &c, k);
        }
        assert!(s.world.log.len() > 10);
    }

    #[test]
    fn misery_causes_breaks() {
        let mut s = sim("chronicler", 6);
        let c = s.content.clone();
        let id = s.world.active_ids()[0];
        for _ in 0..6 {
            s.world.add_thought(&c, id, "child_died", Some(s.world.active_ids()[1]));
            s.world.add_thought(&c, id, th::ROBBED, None);
        }
        s.world.chars[id].traits.retain(|t| t != "loyal");
        for t in ["sibling_died", "partner_died", "parent_died", "wiped", "starving"] {
            s.world.add_thought(&c, id, t, Some(s.world.active_ids()[2]));
        }
        let mut broke = false;
        crate::mood::refresh(&mut s.world, &c, id);
        for _ in 0..2000 {
            s.world.chars[id].last_break_day = -100;
            mental_breaks(&mut s.world, &c);
            if s.world.chars[id].last_break_day != -100 {
                broke = true;
                break;
            }
        }
        assert!(broke, "mood {}", s.world.chars[id].mood);
    }

    #[test]
    fn rivals_claim_realm_firsts_eventually() {
        let mut s = sim("chronicler", 7);
        s.run_days(600);
        assert!(!s.world.realm_firsts.is_empty());
    }
}
