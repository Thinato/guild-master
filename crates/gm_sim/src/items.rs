//! Gear: six slots, quality tiers, affixes, durability, history logs, set bonuses.

use serde::{Deserialize, Serialize};
use slotmap::{Key, KeyData};

use crate::character::CharId;
use crate::content::{ContentDb, Quality, Slot};
use crate::stats::{self, Domain, Stat};
use crate::world::World;

slotmap::new_key_type! {
    pub struct ItemId;
}

impl ItemId {
    pub fn to_u64(self) -> u64 {
        self.data().as_ffi()
    }
    pub fn from_u64(v: u64) -> ItemId {
        KeyData::from_ffi(v).into()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub def: String,
    pub quality: Quality,
    pub durability: f32,
    pub affixes: Vec<String>,
    /// Kills, previous owners, where it dropped, who made it.
    pub history: Vec<String>,
    pub owner: Option<CharId>,
    pub maker: Option<CharId>,
    pub heirloom: bool,
    pub bequeathed_by: Option<CharId>,
}

pub fn display_name(content: &ContentDb, item: &Item) -> String {
    let def = &content.items[&item.def];
    let mut s = format!("{:?} {}", item.quality, def.name);
    if let Some(a) = item.affixes.first() {
        s = format!("{s} {}", content.affixes[a].name);
    }
    s
}

pub fn roll_quality(world: &mut World, content: &ContentDb, luck: f32) -> Quality {
    let bal = &content.balance.loot;
    let weights: Vec<f32> = Quality::ALL
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let w = bal.quality_weights.get(q).copied().unwrap_or(0.0);
            // Luck tilts weight toward the higher tiers.
            w * (1.0 + luck * bal.luck_shift).max(0.05).powf(i as f32 - 1.5)
        })
        .collect();
    Quality::ALL[world.rng.weighted(&weights).unwrap_or(1)]
}

/// Create a new item and record its origin in its history.
pub fn create(world: &mut World, content: &ContentDb, def: &str, quality: Quality, origin: String) -> ItemId {
    let n = content.balance.loot.affixes_by_quality.get(&quality).copied().unwrap_or(0);
    let affix_ids: Vec<&String> = content.affixes.keys().collect();
    let weights: Vec<f32> = content.affixes.values().map(|a| a.weight).collect();
    let mut affixes = Vec::new();
    for _ in 0..n {
        if let Some(i) = world.rng.weighted(&weights)
            && !affixes.contains(affix_ids[i])
        {
            affixes.push(affix_ids[i].clone());
        }
    }
    let date = crate::calendar::format(&content.balance.calendar, world.tick);
    world.items.insert(Item {
        def: def.to_string(),
        quality,
        durability: content.balance.loot.max_durability,
        affixes,
        history: vec![format!("{date}: {origin}")],
        owner: None,
        maker: None,
        heirloom: false,
        bequeathed_by: None,
    })
}

pub fn add_history(world: &mut World, content: &ContentDb, item: ItemId, entry: String) {
    let date = crate::calendar::format(&content.balance.calendar, world.tick);
    world.items[item].history.push(format!("{date}: {entry}"));
}

pub fn can_use(world: &World, content: &ContentDb, who: CharId, item: ItemId) -> bool {
    let c = &world.chars[who];
    let def = &content.items[&world.items[item].def];
    let class = &content.classes[&c.class];
    let armor_ok = def.armor_type.is_none_or(|t| t == class.armor);
    let class_ok = def.classes.is_empty() || def.classes.contains(&c.class);
    armor_ok && class_ok
}

/// How good an item is for anyone, as one number.
pub fn score(content: &ContentDb, item: &Item) -> f32 {
    let bal = &content.balance.loot;
    let def = &content.items[&item.def];
    let q = bal.quality_mult.get(&item.quality).copied().unwrap_or(1.0);
    (def.power * 100.0 * bal.score_power + def.armor * bal.score_armor) * q
        + (item.affixes.len() + def.mods.len()) as f32 * bal.score_affix
}

/// Score gain if `who` equipped `item` instead of what they have in that slot.
pub fn upgrade_value(world: &World, content: &ContentDb, who: CharId, item: ItemId) -> f32 {
    if !can_use(world, content, who, item) {
        return f32::NEG_INFINITY;
    }
    let slot = content.items[&world.items[item].def].slot;
    let current = world.chars[who].equipment.get(&slot).map(|&i| score(content, &world.items[i])).unwrap_or(0.0);
    score(content, &world.items[item]) - current
}

/// Equip an item; whatever was in the slot goes back to the vault.
pub fn equip(world: &mut World, content: &ContentDb, who: CharId, item: ItemId) -> Option<ItemId> {
    let slot = content.items[&world.items[item].def].slot;
    equip_in(world, content, who, item, slot)
}

pub fn equip_in(world: &mut World, content: &ContentDb, who: CharId, item: ItemId, slot: Slot) -> Option<ItemId> {
    let old = world.chars[who].equipment.insert(slot, item);
    if let Some(o) = old {
        world.items[o].owner = None;
    }
    if world.items[item].owner != Some(who) {
        let name = world.chars[who].full_name();
        world.items[item].owner = Some(who);
        add_history(world, content, item, format!("Now carried by {name}."));
    }
    old
}

/// Stat contribution of everything a character wears (broken gear gives nothing).
pub fn gear_stat(world: &World, content: &ContentDb, who: CharId, stat: Stat, domain: Option<Domain>) -> f32 {
    let bal = &content.balance.loot;
    let c = &world.chars[who];
    let mut total = 0.0;
    let mut set_counts: std::collections::BTreeMap<&str, usize> = Default::default();
    for (&slot, &id) in &c.equipment {
        let Some(item) = world.items.get(id) else { continue };
        if item.durability <= 0.0 {
            continue;
        }
        let def = &content.items[&item.def];
        let q = bal.quality_mult.get(&item.quality).copied().unwrap_or(1.0);
        let keepsake = slot == Slot::Relic && def.slot != Slot::Relic;
        if !keepsake {
            if stat == Stat::Power {
                total += def.power * q;
            }
            if stat == Stat::Armor {
                total += def.armor * q / 100.0;
            }
            total += stats::sum(&def.mods, stat, domain);
            if let Some(s) = &def.set {
                *set_counts.entry(s).or_default() += 1;
            }
        }
        for a in &item.affixes {
            total += stats::sum(&content.affixes[a].mods, stat, domain);
        }
    }
    for (set, n) in set_counts {
        let def = &content.sets[set];
        if n >= def.pieces {
            total += stats::sum(&def.mods, stat, domain);
        }
    }
    total
}

/// Wear down everything a character has equipped.
pub fn wear(world: &mut World, who: CharId, amount: f32) {
    let ids: Vec<ItemId> = world.chars[who].equipment.values().copied().collect();
    for id in ids {
        if let Some(i) = world.items.get_mut(id) {
            i.durability = (i.durability - amount).max(0.0);
        }
    }
}

/// Repair all equipped gear across the guild. Returns gold spent.
pub fn repair_all(world: &mut World, content: &ContentDb) -> i64 {
    let bal = &content.balance.loot;
    let mut missing = 0.0;
    for (_, item) in world.items.iter_mut().filter(|(_, i)| i.owner.is_some()) {
        missing += bal.max_durability - item.durability;
        item.durability = bal.max_durability;
    }
    let cost = (missing * bal.repair_gold_per_point).ceil() as i64;
    world.gold -= cost;
    cost
}

/// Give every unowned (vault) item to the active member it upgrades most.
pub fn auto_equip_vault(world: &mut World, content: &ContentDb) -> usize {
    let vault: Vec<ItemId> = world.items.iter().filter(|(_, i)| i.owner.is_none()).map(|(id, _)| id).collect();
    let mut given = 0;
    for item in vault {
        let best = world
            .active_ids()
            .into_iter()
            .map(|c| (c, upgrade_value(world, content, c, item)))
            .filter(|(_, v)| *v > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((who, _)) = best {
            let iname = display_name(content, &world.items[item]);
            let text = format!("{} now uses {iname} from the vault.", world.chars[who].full_name());
            equip(world, content, who, item);
            world.log(crate::world::LogCategory::Loot, false, vec![who], text);
            given += 1;
        }
    }
    given
}

/// Starter kit for a new member: a weapon for their class and body armor of their type.
pub fn starter_kit(world: &mut World, content: &ContentDb, who: CharId) {
    let class = world.chars[who].class.clone();
    let armor = content.classes[&class].armor;
    let q = content.balance.loot.starting_quality;
    let picks: Vec<String> = content
        .items
        .values()
        .filter(|d| d.level <= 5)
        .filter(|d| {
            (d.slot == Slot::MainHand && d.classes.contains(&class))
                || (d.slot == Slot::Body && d.armor_type == Some(armor))
        })
        .map(|d| d.id.clone())
        .collect();
    for def in picks {
        let id = create(world, content, &def, q, "Issued from the guild armory.".into());
        equip(world, content, who, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{self, Spawn};

    #[test]
    fn gear_adds_stats_and_breaks() {
        let content = ContentDb::builtin();
        let mut w = World::new(1);
        let id = generate::spawn_random(&mut w, &content, &Spawn { class: Some("warrior".into()), ..Spawn::adult(10) });
        let base = gear_stat(&w, &content, id, Stat::Resist, Some(Domain::Fire));
        let plate = create(&mut w, &content, "emberite_plate", Quality::Common, "test".into());
        assert!(can_use(&w, &content, id, plate));
        equip(&mut w, &content, id, plate);
        assert!(gear_stat(&w, &content, id, Stat::Resist, Some(Domain::Fire)) > base + 0.2);
        assert!(w.stat(&content, id, Stat::Armor, None) > 0.2);
        w.items[plate].durability = 0.0;
        assert_eq!(gear_stat(&w, &content, id, Stat::Resist, Some(Domain::Fire)), base);
        // Mages cannot wear plate.
        let mage = generate::spawn_random(&mut w, &content, &Spawn { class: Some("mage".into()), ..Spawn::adult(10) });
        assert!(!can_use(&w, &content, mage, plate));
    }

    #[test]
    fn set_bonus_needs_enough_pieces() {
        let content = ContentDb::builtin();
        let mut w = World::new(2);
        let id = generate::spawn_random(&mut w, &content, &Spawn { class: Some("warrior".into()), ..Spawn::adult(20) });
        let a = create(&mut w, &content, "ashmaw_fang", Quality::Common, "t".into());
        equip(&mut w, &content, id, a);
        let one = gear_stat(&w, &content, id, Stat::Damage, None);
        let b = create(&mut w, &content, "wyrmscale_breastplate", Quality::Common, "t".into());
        equip(&mut w, &content, id, b);
        assert!(gear_stat(&w, &content, id, Stat::Damage, None) > one);
    }

    #[test]
    fn luck_improves_quality() {
        let content = ContentDb::builtin();
        let mut w = World::new(3);
        let avg = |w: &mut World, luck| (0..500).map(|_| roll_quality(w, &content, luck) as u32).sum::<u32>();
        let (plain, lucky) = (avg(&mut w, 0.0), avg(&mut w, 0.6));
        assert!(lucky > plain, "{lucky} <= {plain}");
    }
}
