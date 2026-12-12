//! Loot drama: drops, the four loot policies, the thoughts they cause, ninja-looting,
//! heirlooms and bodies left behind.

use serde::{Deserialize, Serialize};

use crate::character::{CharId, LifeStatus};
use crate::content::{ContentDb, RelKind, Slot, TraitFlag};
use crate::ids::thought as th;
use crate::items::{self, ItemId};
use crate::relations::{self, opinion};
use crate::stats::Stat;
use crate::world::{LogCategory, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LootPolicy {
    MasterLooter,
    NeedGreed,
    LootCouncil,
    Dkp,
}

/// An item waiting for the master looter's decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingLoot {
    pub item: ItemId,
    pub candidates: Vec<CharId>,
    pub source: String,
}

/// A body left in a dungeon after a wipe; its gear stays with it until recovered.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Body {
    pub who: CharId,
    pub dungeon: String,
    pub items: Vec<ItemId>,
}

fn loot_scale(world: &World, content: &ContentDb, who: CharId) -> f32 {
    1.0 + world.stat(content, who, Stat::LootMood, None)
}

fn has_flag(world: &World, content: &ContentDb, who: CharId, flag: TraitFlag) -> bool {
    world.chars[who].traits.iter().any(|t| content.trait_has_flag(t, flag))
}

/// Roll a boss's loot table. Returns new items (in the vault, unowned).
pub fn roll_drops(world: &mut World, content: &ContentDb, enemy: &str, party: &[CharId], place: &str) -> Vec<ItemId> {
    let def = &content.enemies[enemy];
    if def.loot.is_empty() || def.drops == 0 {
        return Vec::new();
    }
    let luck =
        party.iter().map(|&p| world.stat(content, p, Stat::LootLuck, None)).sum::<f32>() / party.len().max(1) as f32;
    let mut weights: Vec<f32> = def.loot.iter().map(|(_, w)| *w).collect();
    let mut out = Vec::new();
    for _ in 0..def.drops {
        let Some(i) = world.rng.weighted(&weights) else { break };
        weights[i] = 0.0; // no duplicates from one kill
        let q = items::roll_quality(world, content, luck);
        let origin = format!("Dropped by {} in {place}.", def.name);
        out.push(items::create(world, content, &def.loot[i].0, q, origin));
    }
    out
}

/// Who in the party would take this item: can use it and it is an upgrade.
pub fn wanters(world: &World, content: &ContentDb, item: ItemId, party: &[CharId]) -> Vec<CharId> {
    party
        .iter()
        .copied()
        .filter(|&p| world.chars[p].is_active() && items::upgrade_value(world, content, p, item) > 0.0)
        .collect()
}

/// Distribute drops under the guild's policy. Under master looter with `auto_loot` off,
/// items wait in `world.pending_loot` for `assign`.
pub fn distribute(world: &mut World, content: &ContentDb, drops: Vec<ItemId>, party: &[CharId], source: &str) {
    let bal = &content.balance.loot;
    for &p in party {
        *world.dkp.entry(p).or_default() += bal.dkp_per_run;
    }
    for item in drops {
        let want = wanters(world, content, item, party);
        let usable: Vec<CharId> = party
            .iter()
            .copied()
            .filter(|&p| world.chars[p].is_active() && items::can_use(world, content, p, item))
            .collect();
        match world.loot_policy {
            LootPolicy::MasterLooter if !world.auto_loot => {
                world.pending_loot.push(PendingLoot { item, candidates: want, source: source.to_string() });
            }
            LootPolicy::MasterLooter => {
                let best = want.iter().copied().max_by(|a, b| {
                    items::upgrade_value(world, content, *a, item)
                        .total_cmp(&items::upgrade_value(world, content, *b, item))
                });
                match best {
                    Some(w) => award(world, content, item, w, &want, "master looter"),
                    None => vault(world, content, item),
                }
            }
            LootPolicy::NeedGreed => need_greed(world, content, item, &usable, &want),
            LootPolicy::LootCouncil => council(world, content, item, &want, party),
            LootPolicy::Dkp => dkp(world, content, item, &want),
        }
    }
}

fn vault(world: &mut World, content: &ContentDb, item: ItemId) {
    let name = items::display_name(content, &world.items[item]);
    items::add_history(world, content, item, "Nobody needed it; stored in the vault.".into());
    world.log(LogCategory::Loot, false, vec![], format!("{name} goes to the guild vault."));
}

/// Master looter decision (player command).
pub fn assign(world: &mut World, content: &ContentDb, item: ItemId, to: CharId) -> Result<(), String> {
    let pos =
        world.pending_loot.iter().position(|p| p.item == item).ok_or("that item is not waiting for a decision")?;
    if !items::can_use(world, content, to, item) {
        return Err(format!("{} cannot use that", world.chars[to].name));
    }
    let p = world.pending_loot.remove(pos);
    award(world, content, item, to, &p.candidates, "master looter");
    Ok(())
}

/// Give an item to `winner`; everyone else who wanted it reacts.
fn award(world: &mut World, content: &ContentDb, item: ItemId, winner: CharId, wanted: &[CharId], how: &str) {
    let name = items::display_name(content, &world.items[item]);
    let wname = world.chars[winner].full_name();
    items::add_history(world, content, item, format!("Awarded to {wname} ({how})."));
    if items::upgrade_value(world, content, winner, item) > 0.0 {
        items::equip(world, content, winner, item);
    } else {
        world.items[item].owner = Some(winner);
    }
    world.chars[winner].loot_count += 1;
    if wanted.contains(&winner) {
        let s = loot_scale(world, content, winner);
        world.add_thought_scaled(content, winner, th::GOT_DROP, None, s);
    }
    let fair = how == "need or greed";
    for &l in wanted.iter().filter(|&&l| l != winner) {
        let s = loot_scale(world, content, l);
        world.add_thought_scaled(content, l, if fair { th::LOST_ROLL } else { th::PASSED_OVER }, None, s);
        if relations::has_kind(world, l, winner, RelKind::Rival) {
            world.add_thought_scaled(content, l, th::RIVAL_GOT_DROP, Some(winner), s);
        }
    }
    if how == "master looter" {
        let actives = world.active_ids();
        let avg = actives.iter().map(|&a| world.chars[a].loot_count).sum::<u32>() / actives.len().max(1) as u32;
        if world.chars[winner].loot_count > avg + content.balance.loot.favoritism_margin {
            for &o in actives.iter().filter(|&&o| o != winner) {
                world.add_thought(content, o, th::FAVORITISM, Some(winner));
            }
        }
    }
    world.log(LogCategory::Loot, false, vec![winner], format!("{wname} receives {name} ({how})."));
}

fn need_greed(world: &mut World, content: &ContentDb, item: ItemId, usable: &[CharId], want: &[CharId]) {
    if usable.is_empty() {
        return vault(world, content, item);
    }
    let rolls: Vec<(CharId, i64)> = usable.iter().map(|&c| (c, world.rng.range_i(1, 100))).collect();
    let winner = rolls.iter().max_by_key(|(_, r)| *r).map(|(c, _)| *c).unwrap();
    // Weak rules invite a greedy, unhappy member to grab it and run.
    let bal = &content.balance.loot;
    if let Some(&thief) = want.iter().find(|&&c| {
        c != winner && has_flag(world, content, c, TraitFlag::NinjaLooter) && world.chars[c].mood < bal.ninja_mood_max
    }) && world.rng.chance(bal.ninja_chance)
    {
        return ninja_loot(world, content, item, thief);
    }
    award(world, content, item, winner, want, "need or greed");
}

fn ninja_loot(world: &mut World, content: &ContentDb, item: ItemId, thief: CharId) {
    let name = items::display_name(content, &world.items[item]);
    let tname = world.chars[thief].full_name();
    items::add_history(world, content, item, format!("Stolen by {tname}, who vanished with it."));
    world.items[item].owner = Some(thief);
    let day = world.day();
    world.chars[thief].status = LifeStatus::Departed { day, reason: format!("ninja-looted {name}") };
    for o in world.active_ids() {
        relations::change_opinion(world, content, o, thief, -40.0);
    }
    let text = format!(
        "{tname} ninja-looted {name} and vanished in the night, taking their gear. A manhunt would be... expensive."
    );
    world.log(LogCategory::Loot, true, vec![thief], text);
}

/// Officers vote: upgrade value plus personal bias toward people they like.
fn council(world: &mut World, content: &ContentDb, item: ItemId, want: &[CharId], party: &[CharId]) {
    if want.is_empty() {
        return vault(world, content, item);
    }
    let bal = &content.balance.loot;
    let members = council_members(world, content);
    let mut votes: std::collections::BTreeMap<CharId, u32> = Default::default();
    for &officer in &members {
        let pick = want.iter().copied().max_by(|a, b| {
            let s = |c: CharId| {
                items::upgrade_value(world, content, c, item) + opinion(world, officer, c) / 100.0 * bal.council_bias
            };
            s(*a).total_cmp(&s(*b))
        });
        if let Some(p) = pick {
            *votes.entry(p).or_default() += 1;
        }
    }
    let winner = votes.iter().max_by_key(|(_, v)| **v).map(|(c, _)| *c).unwrap_or(want[0]);
    award(world, content, item, winner, want, "loot council");
    let friend_of_council =
        members.iter().any(|&m| m != winner && relations::has_kind(world, m, winner, RelKind::Friend))
            || members.contains(&winner);
    if friend_of_council {
        for &l in want.iter().filter(|&&l| l != winner && party.contains(&l)) {
            world.add_thought(content, l, th::COUNCIL_RIGGED, None);
        }
    }
}

/// The loot council: designated officers, or the highest-level members.
pub fn council_members(world: &World, content: &ContentDb) -> Vec<CharId> {
    let mut officers: Vec<CharId> = world.officers.iter().copied().filter(|&o| world.chars[o].is_active()).collect();
    if officers.is_empty() {
        officers = world.active_ids();
        officers.sort_by_key(|&o| std::cmp::Reverse(world.chars[o].level));
        officers.truncate(content.balance.loot.council_size);
    }
    officers
}

fn dkp(world: &mut World, content: &ContentDb, item: ItemId, want: &[CharId]) {
    if want.is_empty() {
        return vault(world, content, item);
    }
    let bal = &content.balance.loot;
    let winner = want.iter().copied().max_by_key(|c| world.dkp.get(c).copied().unwrap_or(0)).unwrap();
    *world.dkp.entry(winner).or_default() -= bal.dkp_item_cost;
    let today = world.day();
    for &l in want.iter().filter(|&&l| l != winner) {
        if today - world.chars[l].joined_day < bal.dkp_newcomer_days {
            world.add_thought(content, l, th::LOCKED_OUT, None);
        }
    }
    award(world, content, item, winner, want, "DKP");
}

/// On death: the best piece of gear passes to the closest kin as an heirloom keepsake.
/// If the body lies in a dungeon, its gear stays there until a recovery party brings it home.
pub fn on_death(world: &mut World, content: &ContentDb, dead: CharId, body_in: Option<&str>) {
    let gear: Vec<ItemId> = world.chars[dead].equipment.values().copied().collect();
    if let Some(dungeon) = body_in {
        world.chars[dead].equipment.clear();
        world.bodies.push(Body { who: dead, dungeon: dungeon.to_string(), items: gear });
        let text = format!(
            "{}'s body lies in {dungeon}, still wearing their gear. A recovery party could bring it home.",
            world.chars[dead].full_name()
        );
        world.log(LogCategory::Death, true, vec![dead], text);
        return;
    }
    bequeath(world, content, dead, gear);
}

fn bequeath(world: &mut World, content: &ContentDb, dead: CharId, gear: Vec<ItemId>) {
    world.chars[dead].equipment.clear();
    let Some(&best) = gear
        .iter()
        .max_by(|a, b| items::score(content, &world.items[**a]).total_cmp(&items::score(content, &world.items[**b])))
    else {
        return;
    };
    for &g in &gear {
        world.items[g].owner = None;
    }
    let kin = relations::kin(world, dead);
    let order = [RelKind::Child, RelKind::Sibling, RelKind::Partner, RelKind::Parent];
    let heir = order
        .iter()
        .find_map(|k| kin.iter().find(|(c, kind)| kind == k && world.chars[*c].is_alive()).map(|(c, _)| *c));
    let Some(heir) = heir else { return };
    let item_name = items::display_name(content, &world.items[best]);
    let (dname, hname) = (world.chars[dead].full_name(), world.chars[heir].full_name());
    world.items[best].heirloom = true;
    world.items[best].bequeathed_by = Some(dead);
    items::add_history(world, content, best, format!("Bequeathed by {dname} to {hname}."));
    // Carried in the relic slot as a keepsake (unless the heir already carries an heirloom).
    let relic_free = world.chars[heir].equipment.get(&Slot::Relic).is_none_or(|&r| !world.items[r].heirloom);
    if relic_free {
        items::equip_in(world, content, heir, best, Slot::Relic);
    } else {
        world.items[best].owner = Some(heir);
    }
    let text = format!("{hname} inherits {dname}'s {item_name}. Its history log goes with it.");
    world.log(LogCategory::Family, true, vec![heir, dead], text);
}

/// A successful run to a dungeon brings home any bodies left there.
pub fn recover_bodies(world: &mut World, content: &ContentDb, dungeon: &str) {
    let (here, rest): (Vec<Body>, Vec<Body>) =
        std::mem::take(&mut world.bodies).into_iter().partition(|b| b.dungeon == dungeon);
    world.bodies = rest;
    for b in here {
        let text = format!(
            "The party recovered {}'s body from {dungeon} and brought it home.",
            world.chars[b.who].full_name()
        );
        world.log(LogCategory::Death, true, vec![b.who], text);
        bequeath(world, content, b.who, b.items);
    }
}

/// Situational loot thoughts: heirloom keepsakes, gear made by friends, broken gear.
pub fn situational(world: &World, who: CharId) -> Vec<(&'static str, Option<CharId>)> {
    let mut out = Vec::new();
    let c = &world.chars[who];
    for &i in c.equipment.values() {
        let item = &world.items[i];
        if item.heirloom {
            out.push((th::CARRIES_HEIRLOOM, item.bequeathed_by));
        }
        if let Some(m) = item.maker
            && m != who
            && (relations::has_kind(world, who, m, RelKind::Friend)
                || relations::kin(world, who).iter().any(|(k, _)| *k == m))
        {
            out.push((th::WEARING_FRIENDS_WORK, Some(m)));
        }
    }
    if c.equipment.values().any(|&i| world.items[i].durability <= 0.0) {
        out.push((th::BROKEN_GEAR, None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Quality;
    use crate::generate::{self, Spawn};

    fn party(seed: u64) -> (ContentDb, World, Vec<CharId>) {
        let content = ContentDb::builtin();
        let mut w = World::new(seed);
        w.auto_loot = true;
        let p: Vec<CharId> = (0..4)
            .map(|_| {
                generate::spawn_random(&mut w, &content, &Spawn { class: Some("warrior".into()), ..Spawn::adult(16) })
            })
            .collect();
        for &c in &p {
            w.chars[c].traits.clear();
        }
        (content, w, p)
    }

    #[test]
    fn master_looter_gives_to_biggest_upgrade_and_others_feel_passed_over() {
        let (content, mut w, p) = party(1);
        let helm = items::create(&mut w, &content, "emberforged_helm", Quality::Fine, "t".into());
        distribute(&mut w, &content, vec![helm], &p, "test");
        let winner = w.items[helm].owner.expect("someone got it");
        assert!(w.chars[winner].thoughts.iter().any(|t| t.id == th::GOT_DROP));
        let passed = p
            .iter()
            .filter(|&&c| c != winner)
            .filter(|&&c| w.chars[c].thoughts.iter().any(|t| t.id == th::PASSED_OVER))
            .count();
        assert_eq!(passed, 3);
    }

    #[test]
    fn pending_loot_waits_for_master_looter() {
        let (content, mut w, p) = party(2);
        w.auto_loot = false;
        let helm = items::create(&mut w, &content, "emberforged_helm", Quality::Fine, "t".into());
        distribute(&mut w, &content, vec![helm], &p, "test");
        assert_eq!(w.pending_loot.len(), 1);
        assign(&mut w, &content, helm, p[2]).unwrap();
        assert_eq!(w.items[helm].owner, Some(p[2]));
        assert!(w.pending_loot.is_empty());
    }

    #[test]
    fn greedy_unhappy_members_ninja_loot_under_need_greed() {
        let mut stolen = false;
        for seed in 0..40 {
            let (content, mut w, p) = party(seed);
            w.loot_policy = LootPolicy::NeedGreed;
            for &c in &p {
                w.chars[c].traits = vec!["greedy".into()];
                w.chars[c].mood = 10.0;
            }
            let helm = items::create(&mut w, &content, "emberforged_helm", Quality::Fine, "t".into());
            distribute(&mut w, &content, vec![helm], &p, "test");
            if p.iter().any(|&c| matches!(w.chars[c].status, LifeStatus::Departed { .. })) {
                stolen = true;
                break;
            }
        }
        assert!(stolen);
    }

    #[test]
    fn dkp_favors_points_and_locks_out_newcomers() {
        let (content, mut w, p) = party(3);
        w.loot_policy = LootPolicy::Dkp;
        w.dkp.insert(p[3], 500);
        w.chars[p[0]].joined_day = w.day();
        let helm = items::create(&mut w, &content, "emberforged_helm", Quality::Fine, "t".into());
        distribute(&mut w, &content, vec![helm], &p, "test");
        assert_eq!(w.items[helm].owner, Some(p[3]));
        assert!(w.chars[p[0]].thoughts.iter().any(|t| t.id == th::LOCKED_OUT));
    }

    #[test]
    fn heirloom_passes_to_child_with_history() {
        let (content, mut w, p) = party(4);
        let child = generate::spawn_random(&mut w, &content, &Spawn::adult(5));
        relations::add_kin(&mut w, &content, p[0], child, RelKind::Child);
        let sword = items::create(&mut w, &content, "ashmaw_fang", Quality::Masterwork, "t".into());
        items::equip(&mut w, &content, p[0], sword);
        crate::life::kill(&mut w, &content, p[0], "test", None, None);
        assert_eq!(w.items[sword].owner, Some(child));
        assert!(w.items[sword].heirloom);
        assert!(w.items[sword].history.iter().any(|h| h.contains("Bequeathed")));
        assert_eq!(w.chars[child].equipment.get(&Slot::Relic), Some(&sword));
    }
}
