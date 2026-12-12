//! The guild hall: rooms on a grid (build, upgrade, demolish), what they do for the people who
//! use them, crafting stations and their quality ceilings, the storehouse (capacity and
//! spoilage), stockpile alerts, wages, and supplies packed for expeditions.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::character::CharId;
use crate::content::{Activity, ContentDb, Quality, RoomDef, RoomTier, SupplyKind};
use crate::ids::thought as th;
use crate::world::{LogCategory, World};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub id: u32,
    pub kind: String,
    pub tier: usize,
    pub x: i32,
    pub y: i32,
}

impl Room {
    pub fn def<'a>(&self, content: &'a ContentDb) -> &'a RoomDef {
        &content.rooms[&self.kind]
    }
    pub fn tier_def<'a>(&self, content: &'a ContentDb) -> &'a RoomTier {
        &self.def(content).tiers[self.tier]
    }
}

/// Lay out the starting hall and default policies.
pub fn init(world: &mut World, content: &ContentDb) {
    world.rooms.clear();
    for (kind, x, y) in &content.hall_start {
        let id = world.next_room_id;
        world.next_room_id += 1;
        world.rooms.push(Room { id, kind: kind.clone(), tier: 0, x: *x, y: *y });
    }
    world.wage = content.balance.hall.starting_wage;
    for (m, n) in &content.balance.hall.starting_stock {
        *world.stockpile.entry(m.clone()).or_default() += n;
    }
    world.packing = content.balance.hall.default_packing.iter().cloned().collect();
}

/// The best room serving an activity, if any.
pub fn room_for<'a>(world: &'a World, content: &ContentDb, activity: Activity) -> Option<&'a Room> {
    world.rooms.iter().filter(|r| r.def(content).activities.contains(&activity)).max_by_key(|r| r.tier)
}

fn served_by_any_kind(content: &ContentDb, activity: Activity) -> bool {
    content.rooms.values().any(|r| r.activities.contains(&activity))
}

/// Multiplier on need restoration (and activity benefits) from the room an activity uses.
pub fn restore_mult(world: &World, content: &ContentDb, activity: Activity) -> f32 {
    match room_for(world, content, activity) {
        Some(r) => r.tier_def(content).restore_mult,
        None if served_by_any_kind(content, activity) => content.balance.hall.missing_room_mult,
        None => 1.0,
    }
}

/// The impressiveness thought for doing an activity in the hall (or for lacking the room).
pub fn activity_thought(world: &World, content: &ContentDb, activity: Activity) -> Option<String> {
    match room_for(world, content, activity) {
        Some(r) => r.tier_def(content).thought.clone(),
        None if served_by_any_kind(content, activity) => Some(th::NO_ROOM.to_string()),
        None => None,
    }
}

/// Best quality a profession's station allows, or None if the hall has no station for it.
/// Professions no room lists (none in the default data) need no station.
pub fn station_ceiling(world: &World, content: &ContentDb, profession: &str) -> Option<Quality> {
    let needs_station = content.rooms.values().any(|r| r.stations.iter().any(|s| s == profession));
    if !needs_station {
        return Some(Quality::Legendary);
    }
    world
        .rooms
        .iter()
        .filter(|r| r.def(content).stations.iter().any(|s| s == profession))
        .map(|r| r.tier_def(content).quality_ceiling.unwrap_or(Quality::Legendary))
        .max()
}

/// Stockpile capacity per material (sum of storehouse tiers). Zero storage = 10.
pub fn capacity(world: &World, content: &ContentDb) -> u32 {
    world.rooms.iter().map(|r| r.tier_def(content).capacity).sum::<u32>().max(10)
}

fn spoil_mult(world: &World, content: &ContentDb) -> f32 {
    world
        .rooms
        .iter()
        .filter(|r| r.tier_def(content).capacity > 0)
        .map(|r| r.tier_def(content).spoil_mult)
        .fold(1.0, f32::min)
}

fn cells(content: &ContentDb, kind: &str, x: i32, y: i32) -> (i32, i32, i32, i32) {
    let (w, h) = content.rooms[kind].size;
    (x, y, x + w, y + h)
}

fn overlaps(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

fn pay(world: &mut World, content: &ContentDb, gold: i64, materials: &[(String, u32)]) -> Result<(), String> {
    if world.gold < gold {
        return Err(format!("needs {gold} gold"));
    }
    for (m, n) in materials {
        if world.stockpile.get(m).copied().unwrap_or(0) < *n {
            return Err(format!("needs {n} {}", content.materials[m].name.to_lowercase()));
        }
    }
    world.gold -= gold;
    for (m, n) in materials {
        *world.stockpile.get_mut(m).expect("checked") -= n;
    }
    Ok(())
}

pub fn can_place(
    world: &World,
    content: &ContentDb,
    kind: &str,
    x: i32,
    y: i32,
    ignore: Option<u32>,
) -> Result<(), String> {
    let def = content.rooms.get(kind).ok_or_else(|| format!("unknown room {kind}"))?;
    let (gw, gh) = content.hall_grid;
    let r = cells(content, kind, x, y);
    if x < 0 || y < 0 || r.2 > gw || r.3 > gh {
        return Err(format!("{} doesn't fit there", def.name));
    }
    if world.rooms.iter().any(|o| Some(o.id) != ignore && overlaps(r, cells(content, &o.kind, o.x, o.y))) {
        return Err(format!("{} would overlap another room", def.name));
    }
    Ok(())
}

pub fn build(world: &mut World, content: &ContentDb, kind: &str, x: i32, y: i32) -> Result<u32, String> {
    can_place(world, content, kind, x, y, None)?;
    let def = &content.rooms[kind];
    pay(world, content, def.build_cost, &def.build_materials)?;
    let id = world.next_room_id;
    world.next_room_id += 1;
    world.rooms.push(Room { id, kind: kind.to_string(), tier: 0, x, y });
    world.log(
        LogCategory::Economy,
        true,
        vec![],
        format!("The guild builds a new {}.", def.tiers[0].name.to_lowercase()),
    );
    Ok(id)
}

pub fn upgrade(world: &mut World, content: &ContentDb, room: u32) -> Result<(), String> {
    let idx = world.rooms.iter().position(|r| r.id == room).ok_or("no such room")?;
    let def = world.rooms[idx].def(content);
    let next = world.rooms[idx].tier + 1;
    let tier = def.tiers.get(next).ok_or_else(|| format!("the {} is fully upgraded", def.name.to_lowercase()))?;
    pay(world, content, tier.cost, &tier.materials)?;
    world.rooms[idx].tier = next;
    world.log(
        LogCategory::Economy,
        true,
        vec![],
        format!("The {} is upgraded to a {}.", def.name.to_lowercase(), tier.name.to_lowercase()),
    );
    Ok(())
}

pub fn demolish(world: &mut World, content: &ContentDb, room: u32) -> Result<(), String> {
    let idx = world.rooms.iter().position(|r| r.id == room).ok_or("no such room")?;
    let r = world.rooms.remove(idx);
    let refund = (r.def(content).build_cost as f32 * content.balance.hall.demolish_refund) as i64;
    world.gold += refund;
    world.log(
        LogCategory::Economy,
        false,
        vec![],
        format!("The {} was torn down ({refund} gold recovered).", r.tier_def(content).name.to_lowercase()),
    );
    Ok(())
}

pub fn move_room(world: &mut World, content: &ContentDb, room: u32, x: i32, y: i32) -> Result<(), String> {
    let idx = world.rooms.iter().position(|r| r.id == room).ok_or("no such room")?;
    let kind = world.rooms[idx].kind.clone();
    can_place(world, content, &kind, x, y, Some(room))?;
    world.rooms[idx].x = x;
    world.rooms[idx].y = y;
    Ok(())
}

/// Daily: spoilage, storehouse overflow, stockpile alerts, weekly wages.
pub fn daily(world: &mut World, content: &ContentDb) {
    let spoil = spoil_mult(world, content);
    let cap = capacity(world, content);
    let mut rotted = Vec::new();
    let mut overflow = Vec::new();
    for (m, n) in world.stockpile.iter_mut() {
        let rate = content.materials[m].spoil_per_day * spoil;
        if rate > 0.0 && *n > 0 {
            let lost = ((*n as f32) * rate).ceil() as u32;
            *n -= lost.min(*n);
            rotted.push((m.clone(), lost));
        }
        if *n > cap {
            overflow.push((m.clone(), *n - cap));
            *n = cap;
        }
    }
    let name = |m: &str| content.materials[m].name.to_lowercase();
    if !overflow.is_empty() {
        let list: Vec<String> = overflow.iter().map(|(m, n)| format!("{n} {}", name(m))).collect();
        world.log(
            LogCategory::Economy,
            true,
            vec![],
            format!("The storehouse is full; {} had to be left out in the yard and was lost.", list.join(", ")),
        );
    }
    for (m, n) in rotted {
        *world.spoiled.entry(m).or_default() += n;
    }
    alerts(world, content);
    let today = world.day();
    if today > 0 && today % content.balance.calendar.raid_week_days as i64 == 0 {
        wages(world, content);
        let spoiled = std::mem::take(&mut world.spoiled);
        let list: Vec<String> =
            spoiled.iter().filter(|(_, n)| **n > 0).map(|(m, n)| format!("{n} {}", name(m))).collect();
        if !list.is_empty() {
            world.log(
                LogCategory::Economy,
                false,
                vec![],
                format!("Spoiled in storage this week: {}.", list.join(", ")),
            );
        }
    }
}

/// Warn when packed supplies wouldn't cover a full raid.
fn alerts(world: &mut World, content: &ContentDb) {
    let today = world.day();
    let raid_size = content.dungeons.values().map(|d| d.party.1).max().unwrap_or(10) as u32;
    // (material name, have, need) for every packed supply that falls short.
    let short: Vec<(String, u32, u32)> = world
        .packing
        .iter()
        .filter(|(_, per)| **per > 0)
        .filter_map(|(m, per)| {
            let have = world.stockpile.get(m).copied().unwrap_or(0);
            let need = per * raid_size;
            (have < need).then(|| (content.materials[m].name.to_lowercase(), have, need))
        })
        .collect();
    // Only report again when a different set of supplies is short, or after the cooldown.
    let key = short.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(",");
    let repeat = key == world.last_alert && today < world.last_alert_day + content.balance.hall.alert_cooldown_days;
    if !short.is_empty() && !repeat {
        world.last_alert_day = today;
        let list: Vec<String> = short.iter().map(|(n, have, need)| format!("{n} {have}/{need}")).collect();
        world.log(
            LogCategory::Economy,
            true,
            vec![],
            format!("Stockpile alert — not enough for a full raid: {}.", list.join(", ")),
        );
    }
    world.last_alert = key;
}

/// Weekly pay. Members compare their wage with what someone of their level expects.
pub fn wages(world: &mut World, content: &ContentDb) {
    let h = &content.balance.hall;
    let members = world.active_ids();
    let total = world.wage * members.len() as i64;
    if total <= 0 {
        return;
    }
    if world.gold < total {
        for &m in &members {
            world.add_thought(content, m, th::UNPAID, None);
        }
        world.log(
            LogCategory::Economy,
            true,
            vec![],
            format!("The guild can't make payroll ({total} gold). Nobody gets paid this week."),
        );
        return;
    }
    world.gold -= total;
    for &m in &members {
        let expected = world.chars[m].level as f32 * h.expected_wage_per_level;
        let ratio = world.wage as f32 / expected.max(1.0);
        if ratio < h.underpaid_ratio {
            world.add_thought(content, m, th::UNDERPAID, None);
        } else if ratio > h.paid_well_ratio {
            world.add_thought(content, m, th::PAID_WELL, None);
        }
    }
    world.log(LogCategory::Economy, false, vec![], format!("Paid {total} gold in wages."));
}

/// Take the packing plan's supplies for a party out of the stockpile and hand out food and
/// flasks (one of each per member, as far as they go). Returns what is still carried and a
/// description of everything packed.
pub fn pack(world: &mut World, content: &ContentDb, party: &[CharId]) -> (BTreeMap<String, u32>, String) {
    let mut packed = BTreeMap::new();
    for (m, per) in world.packing.clone() {
        let want = per * party.len() as u32;
        let have = world.stockpile.get(&m).copied().unwrap_or(0);
        let take = want.min(have);
        if take > 0 {
            *world.stockpile.get_mut(&m).expect("have") -= take;
            packed.insert(m, take);
        }
    }
    let desc = packed
        .iter()
        .map(|(m, n)| format!("{n} {}", content.materials[m].name.to_lowercase()))
        .collect::<Vec<_>>()
        .join(", ");
    let mut lacking = false;
    for (m, per) in world.packing.clone() {
        let def = &content.materials[&m];
        if !matches!(def.supply, Some(SupplyKind::Food | SupplyKind::Flask)) || per == 0 {
            continue;
        }
        let Some(effect) = def.effect.clone() else { continue };
        for &c in party {
            let n = packed.entry(m.clone()).or_insert(0);
            if *n == 0 {
                lacking = true;
                break;
            }
            *n -= 1;
            world.add_effect(content, c, &effect, None, 1.0);
        }
    }
    packed.retain(|_, n| *n > 0);
    if lacking {
        for &c in party {
            world.add_thought(content, c, th::WENT_WITHOUT_SUPPLIES, None);
        }
    }
    (packed, desc)
}

pub fn supply_count(content: &ContentDb, supplies: &BTreeMap<String, u32>, kind: SupplyKind) -> u32 {
    supplies.iter().filter(|(m, _)| content.materials[*m].supply == Some(kind)).map(|(_, n)| *n).sum()
}

pub fn take_supply(content: &ContentDb, supplies: &mut BTreeMap<String, u32>, kind: SupplyKind, n: u32) {
    let mut left = n;
    for (m, have) in supplies.iter_mut() {
        if content.materials[m].supply == Some(kind) && left > 0 {
            let t = left.min(*have);
            *have -= t;
            left -= t;
        }
    }
    supplies.retain(|_, n| *n > 0);
}

/// Between fights: repair kits patch up whoever's gear is worn.
pub fn use_repair_kits(
    world: &mut World,
    content: &ContentDb,
    party: &[CharId],
    supplies: &mut BTreeMap<String, u32>,
) -> u32 {
    let h = &content.balance.hall;
    let mut used = 0;
    for &c in party {
        if supply_count(content, supplies, SupplyKind::RepairKit) == 0 {
            break;
        }
        let gear: Vec<crate::items::ItemId> = world.chars[c].equipment.values().copied().collect();
        if gear.iter().any(|&i| world.items[i].durability < h.repair_kit_threshold) {
            for i in gear {
                let it = &mut world.items[i];
                it.durability = (it.durability + h.repair_kit_points).min(content.balance.loot.max_durability);
            }
            take_supply(content, supplies, SupplyKind::RepairKit, 1);
            used += 1;
        }
    }
    used
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{NewGame, Sim};
    use std::sync::Arc;

    fn sim() -> Sim {
        Sim::new(Arc::new(ContentDb::builtin()), &NewGame { seed: 3, ..Default::default() })
    }

    #[test]
    fn building_checks_space_and_cost() {
        let mut s = sim();
        let c = s.content.clone();
        assert!(build(&mut s.world, &c, "alchemy_lab", 2, 2).unwrap_err().contains("overlap"));
        assert!(build(&mut s.world, &c, "alchemy_lab", 40, 30).unwrap_err().contains("fit"));
        s.world.stockpile.insert("copper_ore".into(), 20);
        s.world.gold = 1000;
        let id = build(&mut s.world, &c, "alchemy_lab", 36, 20).unwrap();
        assert_eq!(s.world.gold, 1000 - c.rooms["alchemy_lab"].build_cost);
        assert_eq!(station_ceiling(&s.world, &c, "alchemy"), Some(Quality::Fine));
        s.world.stockpile.insert("rough_gem".into(), 1);
        upgrade(&mut s.world, &c, id).unwrap();
        assert_eq!(station_ceiling(&s.world, &c, "alchemy"), Some(Quality::Legendary));
        assert!(upgrade(&mut s.world, &c, id).is_err(), "fully upgraded");
    }

    #[test]
    fn missing_rooms_hurt_and_better_rooms_help() {
        let mut s = sim();
        let c = s.content.clone();
        assert_eq!(restore_mult(&s.world, &c, Activity::Sleep), 1.0);
        let barracks = s.world.rooms.iter().find(|r| r.kind == "barracks").unwrap().id;
        s.world.rooms[0].tier = 2;
        assert!(restore_mult(&s.world, &c, Activity::Sleep) > 1.0);
        demolish(&mut s.world, &c, barracks).unwrap();
        assert!(restore_mult(&s.world, &c, Activity::Sleep) < 1.0);
        assert_eq!(activity_thought(&s.world, &c, Activity::Sleep).as_deref(), Some(th::NO_ROOM));
    }

    #[test]
    fn storehouse_caps_and_spoils() {
        let mut s = sim();
        let c = s.content.clone();
        s.world.stockpile.insert("iron_ore".into(), 500);
        s.world.stockpile.insert("cave_mushroom".into(), 20);
        daily(&mut s.world, &c);
        assert!(s.world.spoiled.get("cave_mushroom").copied().unwrap_or(0) > 0);
        assert_eq!(s.world.stockpile["iron_ore"], capacity(&s.world, &c));
        assert!(s.world.stockpile["cave_mushroom"] < 20);
    }

    #[test]
    fn packing_hands_out_buffs_and_alerts_when_short() {
        let mut s = sim();
        let c = s.content.clone();
        let party: Vec<CharId> = s.world.active_ids().into_iter().take(3).collect();
        s.world.stockpile.insert("hearty_stew".into(), 3);
        s.world.stockpile.insert("bandage".into(), 2);
        let (packed, desc) = pack(&mut s.world, &c, &party);
        assert!(desc.contains("hearty stew"));
        assert!(party.iter().all(|&p| s.world.chars[p].has_effect("well_fed")));
        assert_eq!(supply_count(&c, &packed, SupplyKind::Bandage), 2);
        // No flasks were packed, so they went without.
        assert!(s.world.chars[party[0]].thoughts.iter().any(|t| t.id == th::WENT_WITHOUT_SUPPLIES));
        s.world.last_alert_day = -100;
        alerts(&mut s.world, &c);
        assert!(s.world.log.iter().any(|e| e.text.starts_with("Stockpile alert")));
    }

    #[test]
    fn wages_please_or_anger() {
        let mut s = sim();
        let c = s.content.clone();
        s.world.gold = 0;
        wages(&mut s.world, &c);
        let id = s.world.active_ids()[0];
        assert!(s.world.chars[id].thoughts.iter().any(|t| t.id == th::UNPAID));
        s.world.gold = 100_000;
        s.world.wage = 500;
        wages(&mut s.world, &c);
        assert!(s.world.chars[id].thoughts.iter().any(|t| t.id == th::PAID_WELL));
    }
}
