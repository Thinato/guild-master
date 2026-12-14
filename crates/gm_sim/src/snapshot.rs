//! Snapshots: plain, serializable views of the world for presentation layers.
//! Ids are `u64` (`CharId::to_u64`) so they cross any language boundary unchanged.

use serde::{Deserialize, Serialize};

use crate::character::{CharId, LifeStatus};
use crate::combat::{Side, UnitState};
use crate::content::{ContentDb, Slot};
use crate::expedition::Phase;
use crate::relations;
use crate::world::World;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThoughtSnap {
    pub label: String,
    pub mood: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationSnap {
    pub id: u64,
    pub name: String,
    pub kinds: Vec<String>,
    pub opinion: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemSnap {
    pub id: u64,
    pub slot: String,
    pub name: String,
    pub quality: String,
    pub durability: f32,
    pub heirloom: bool,
    pub history: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillSnap {
    pub id: String,
    pub name: String,
    pub level: u32,
    pub passion: String,
    pub priority: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecSnap {
    pub id: String,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharSnap {
    pub id: u64,
    pub name: String,
    pub full_name: String,
    pub status: String,
    pub age: u32,
    pub class: String,
    pub class_name: String,
    pub level: u32,
    pub spec: Option<String>,
    pub spec_name: Option<String>,
    pub role: String,
    pub preferred_spec: Option<String>,
    pub specs: Vec<SpecSnap>,
    pub can_choose_spec: bool,
    pub mood: f32,
    pub activity: String,
    pub god: Option<String>,
    pub favor: f32,
    pub traits: Vec<String>,
    pub thoughts: Vec<ThoughtSnap>,
    pub needs: Vec<(String, f32)>,
    pub relations: Vec<RelationSnap>,
    pub equipment: Vec<ItemSnap>,
    pub skills: Vec<SkillSnap>,
    pub injuries: Vec<String>,
    pub effects: Vec<String>,
    pub vendetta: Option<String>,
    pub laid_up: bool,
    /// What they are doing this hour and where (None while away or before the first hour).
    pub doing: Option<DoingSnap>,
    /// How they'd lead an expedition: Greedy, Cautious, Reckless or Steady.
    pub leader_style: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoingSnap {
    pub text: String,
    /// Where they're heading or working, in grid cells; None = away from the hall.
    pub at: Option<(f32, f32)>,
    /// Where they are right now, in grid cells.
    pub pos: Option<(f32, f32)>,
    /// Walking this minute.
    pub moving: bool,
    /// Materials in their arms (gatherers on the way to the storehouse).
    pub carrying: u32,
    pub facing: (f32, f32),
    pub pose: String,
    pub with: Vec<u64>,
}

/// Just the people at home, for drawing them every minute without a full snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeopleSnap {
    pub tick: u64,
    pub minute: u32,
    pub people: Vec<(u64, DoingSnap)>,
}

pub fn people(world: &World, content: &ContentDb) -> PeopleSnap {
    let people = world.agents.keys().filter_map(|&id| doing(world, content, id).map(|d| (id.to_u64(), d))).collect();
    PeopleSnap { tick: world.tick, minute: world.minute, people }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WildSnap {
    pub name: String,
    pub verb: String,
    pub profession: String,
    pub x: f32,
    pub y: f32,
    /// Harvests left today.
    pub left: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallenSnap {
    pub id: u64,
    pub name: String,
    pub cause: String,
    pub day: i64,
    pub funeral_held: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogSnap {
    pub seq: u64,
    pub date: String,
    pub letter: bool,
    pub category: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TideSnap {
    pub patch: u32,
    pub ascendant: Vec<String>,
    pub waning: Vec<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DungeonSnap {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub level: u32,
    pub party_min: usize,
    pub party_max: usize,
    pub desc: String,
    pub locked: bool,
    /// Rooms: (name, enemy names, on the main route).
    pub rooms: Vec<(String, Vec<String>, bool)>,
    /// (node id, node name, profession, level, available now)
    pub nodes: Vec<(String, String, String, u32, bool)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitSnap {
    pub idx: usize,
    pub char_id: Option<u64>,
    pub name: String,
    pub enemy: bool,
    pub boss: bool,
    pub role: String,
    pub hp: f32,
    pub max_hp: f32,
    pub shield: f32,
    pub x: f32,
    pub z: f32,
    pub state: String,
    pub casting: Option<String>,
    pub cast_progress: f32,
    pub target: Option<usize>,
    /// Enemies: what to draw them with.
    pub look: Option<crate::content::Look>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HazardSnap {
    pub name: String,
    pub x: f32,
    pub z: f32,
    pub radius: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpeditionSnap {
    pub dungeon: String,
    pub dungeon_name: String,
    /// Room the party is in (or leaving).
    pub room_name: String,
    pub leader: String,
    pub leader_temper: String,
    /// Party position and heading on the map (meters).
    pub party_x: f32,
    pub party_z: f32,
    pub heading_x: f32,
    pub heading_z: f32,
    /// Living party members: (char id, name, class).
    pub party: Vec<(u64, String, String)>,
    /// Who is gathering right now, and at which node position.
    pub gatherer: Option<(u64, f32, f32)>,
    pub map: Vec<MapRoomSnap>,
    pub phase: String,
    pub time: f32,
    pub outcome: Option<String>,
    pub units: Vec<UnitSnap>,
    pub hazards: Vec<HazardSnap>,
    pub events: Vec<String>,
    pub log: Vec<String>,
    pub haul: Vec<(String, u32)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapRoomSnap {
    pub name: String,
    pub x: f32,
    pub z: f32,
    pub w: f32,
    pub h: f32,
    pub links: Vec<usize>,
    /// Unexplored, Cleared, Sneaked, Skipped
    pub state: String,
    pub main: bool,
    pub goal: bool,
    /// Enemies waiting here (not while fighting them): (name, boss, x, z, look).
    pub enemies: Vec<(String, bool, f32, f32, Option<crate::content::Look>)>,
    /// Nodes: (name, profession, x, z, gathered or ruined).
    pub nodes: Vec<(String, String, f32, f32, bool)>,
    /// An unopened gold cache.
    pub cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingLootSnap {
    pub item: u64,
    pub name: String,
    pub candidates: Vec<(u64, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomSnap {
    pub id: u32,
    pub kind: String,
    pub name: String,
    pub tier: usize,
    pub tier_name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub activities: Vec<String>,
    pub stations: Vec<String>,
    pub quality_ceiling: Option<String>,
    /// Furniture in grid cells: (kind, x, y, w, h).
    pub furniture: Vec<(String, f32, f32, f32, f32)>,
    /// Next tier: (name, gold, materials text), if any.
    pub upgrade: Option<(String, i64, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomKindSnap {
    pub id: String,
    pub name: String,
    pub w: i32,
    pub h: i32,
    pub cost: i64,
    pub materials: String,
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkRowSnap {
    pub id: u64,
    pub name: String,
    /// (profession id, level, priority, passion) for every crafting/service profession.
    pub cells: Vec<(String, u32, u8, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HallSnap {
    pub grid: (i32, i32),
    /// Doorway width in the middle of each wall.
    pub door: f32,
    pub rooms: Vec<RoomSnap>,
    pub catalog: Vec<RoomKindSnap>,
    pub work_professions: Vec<(String, String)>,
    pub work_grid: Vec<WorkRowSnap>,
    /// (material id, name, per member, in stock)
    pub packing: Vec<(String, String, u32, u32)>,
    pub wage: i64,
    pub expected_wage: i64,
    pub capacity: u32,
    pub wilds: Vec<WildSnap>,
}

fn materials_text(content: &ContentDb, mats: &[(String, u32)]) -> String {
    mats.iter().map(|(m, n)| format!("{n} {}", content.materials[m].name.to_lowercase())).collect::<Vec<_>>().join(", ")
}

pub fn hall(world: &World, content: &ContentDb) -> HallSnap {
    use crate::content::ProfKind;
    let rooms = world
        .rooms
        .iter()
        .map(|r| {
            let def = r.def(content);
            let t = r.tier_def(content);
            RoomSnap {
                id: r.id,
                kind: r.kind.clone(),
                name: def.name.clone(),
                tier: r.tier,
                tier_name: t.name.clone(),
                x: r.x,
                y: r.y,
                w: def.size.0,
                h: def.size.1,
                activities: def.activities.iter().map(|a| format!("{a:?}")).collect(),
                stations: def.stations.iter().map(|s| content.professions[s].name.clone()).collect(),
                quality_ceiling: (!def.stations.is_empty())
                    .then(|| format!("{:?}", t.quality_ceiling.unwrap_or(crate::content::Quality::Legendary))),
                furniture: crate::places::pieces(content, r)
                    .into_iter()
                    .map(|(p, _)| (format!("{:?}", p.kind), p.x, p.y, p.w, p.h))
                    .collect(),
                upgrade: def
                    .tiers
                    .get(r.tier + 1)
                    .map(|n| (n.name.clone(), n.cost, materials_text(content, &n.materials))),
            }
        })
        .collect();
    let catalog = content
        .rooms
        .values()
        .map(|d| {
            let mut desc = Vec::new();
            if !d.activities.is_empty() {
                desc.push(d.activities.iter().map(|a| format!("{a:?}")).collect::<Vec<_>>().join("/"));
            }
            if !d.stations.is_empty() {
                desc.push(format!(
                    "stations: {}",
                    d.stations.iter().map(|s| content.professions[s].name.clone()).collect::<Vec<_>>().join(", ")
                ));
            }
            RoomKindSnap {
                id: d.id.clone(),
                name: d.name.clone(),
                w: d.size.0,
                h: d.size.1,
                cost: d.build_cost,
                materials: materials_text(content, &d.build_materials),
                desc: desc.join("; "),
            }
        })
        .collect();
    let profs: Vec<(String, String)> = content
        .professions
        .values()
        .filter(|p| p.kind != ProfKind::Gathering)
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect();
    let work_grid = world
        .ids_where(|c| c.is_active())
        .into_iter()
        .map(|id| {
            let c = &world.chars[id];
            WorkRowSnap {
                id: id.to_u64(),
                name: c.name.clone(),
                cells: profs
                    .iter()
                    .map(|(p, _)| {
                        let s = crate::professions::skill(c, p);
                        (p.clone(), s.level, c.work_priority.get(p).copied().unwrap_or(0), format!("{:?}", s.passion))
                    })
                    .collect(),
            }
        })
        .collect();
    let members = world.active_ids();
    let avg_level = members.iter().map(|&m| world.chars[m].level).sum::<u32>() as f32 / members.len().max(1) as f32;
    HallSnap {
        grid: content.hall_grid,
        door: content.hall_door,
        rooms,
        catalog,
        work_professions: profs,
        work_grid,
        packing: content
            .materials
            .values()
            .filter(|m| m.supply.is_some())
            .map(|m| {
                (
                    m.id.clone(),
                    m.name.clone(),
                    world.packing.get(&m.id).copied().unwrap_or(0),
                    world.stockpile.get(&m.id).copied().unwrap_or(0),
                )
            })
            .collect(),
        wage: world.wage,
        expected_wage: (avg_level * content.balance.hall.expected_wage_per_level).round() as i64,
        capacity: crate::hall::capacity(world, content),
        wilds: content
            .wilds
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let used = world.wild_harvests.get(&i).filter(|(d, _)| *d == world.day()).map_or(0, |(_, n)| *n);
                WildSnap {
                    name: w.name.clone(),
                    verb: w.verb.clone(),
                    profession: content.nodes[&w.node].profession.clone(),
                    x: w.pos.0,
                    y: w.pos.1,
                    left: w.daily.saturating_sub(used),
                }
            })
            .collect(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub tick: u64,
    pub date: String,
    pub hour: u32,
    pub minute: u32,
    pub season: String,
    pub guild_name: String,
    pub storyteller: String,
    pub gold: i64,
    pub loot_policy: String,
    pub members: Vec<CharSnap>,
    pub children: Vec<CharSnap>,
    pub fallen: Vec<FallenSnap>,
    pub log: Vec<LogSnap>,
    pub tide: Option<TideSnap>,
    pub omen: Option<TideSnap>,
    pub stockpile: Vec<(String, String, u32)>,
    pub work_orders: Vec<(String, String, u32)>,
    pub recipes: Vec<(String, String, String, u32)>,
    pub dungeons: Vec<DungeonSnap>,
    pub expedition: Option<ExpeditionSnap>,
    pub last_expedition_log: Vec<String>,
    pub pending_loot: Vec<PendingLootSnap>,
    pub rivals: Vec<(String, f32, u32)>,
    pub realm_firsts: Vec<(String, String, i64)>,
    pub hall: HallSnap,
}

fn tide(content: &ContentDb, t: &crate::faith::Tide) -> TideSnap {
    let names = |ids: &[String]| ids.iter().map(|g| content.gods[g].name.clone()).collect();
    TideSnap { patch: t.patch, ascendant: names(&t.ascendant), waning: names(&t.waning), notes: t.notes.clone() }
}

pub fn character(world: &World, content: &ContentDb, id: CharId) -> CharSnap {
    let c = &world.chars[id];
    let class = &content.classes[&c.class];
    let spec = c.spec.as_deref().and_then(|s| class.spec(s));
    let mut relations: Vec<RelationSnap> = world
        .relations
        .get(&id)
        .map(|m| {
            m.iter()
                .filter(|(o, r)| !r.kinds.is_empty() || r.opinion.abs() >= 15.0 && world.chars[**o].is_alive())
                .map(|(o, r)| RelationSnap {
                    id: o.to_u64(),
                    name: world.chars[*o].full_name(),
                    kinds: r.kinds.iter().map(|k| format!("{k:?}")).collect(),
                    opinion: r.opinion,
                })
                .collect()
        })
        .unwrap_or_default();
    relations.sort_by(|a, b| b.kinds.len().cmp(&a.kinds.len()).then(b.opinion.abs().total_cmp(&a.opinion.abs())));
    relations.truncate(10);
    let mut skills: Vec<SkillSnap> = c
        .professions
        .iter()
        .map(|(p, s)| SkillSnap {
            id: p.clone(),
            name: content.professions[p].name.clone(),
            level: s.level,
            passion: format!("{:?}", s.passion),
            priority: c.work_priority.get(p).copied().unwrap_or(0),
        })
        .collect();
    skills.sort_by_key(|s| std::cmp::Reverse(s.level));
    let mut thoughts: Vec<ThoughtSnap> = c
        .thoughts
        .iter()
        .map(|t| ThoughtSnap {
            label: crate::mood::thought_label(world, content, t),
            mood: crate::character::Character::thought_mood(t, content.thought(&t.id).stack_mult),
        })
        .collect();
    thoughts.sort_by(|a, b| b.mood.abs().total_cmp(&a.mood.abs()));
    let equipment = Slot::ALL
        .iter()
        .filter_map(|s| c.equipment.get(s).map(|&i| (s, i)))
        .map(|(s, i)| {
            let it = &world.items[i];
            ItemSnap {
                id: i.to_u64(),
                slot: format!("{s:?}"),
                name: crate::items::display_name(content, it),
                quality: format!("{:?}", it.quality),
                durability: it.durability,
                heirloom: it.heirloom,
                history: it.history.clone(),
            }
        })
        .collect();
    CharSnap {
        id: id.to_u64(),
        name: c.name.clone(),
        full_name: c.full_name(),
        status: match &c.status {
            LifeStatus::Active => "Active".into(),
            LifeStatus::Child => "Child".into(),
            LifeStatus::Dead { cause, .. } => format!("Dead ({cause})"),
            LifeStatus::Departed { reason, .. } => format!("Departed ({reason})"),
        },
        age: crate::life::age(world, content, id),
        class: c.class.clone(),
        class_name: class.name.clone(),
        level: c.level,
        spec: c.spec.clone(),
        spec_name: spec.map(|s| s.name.clone()),
        role: spec.map(|s| format!("{:?}", s.role)).unwrap_or_else(|| "Unspecced".into()),
        preferred_spec: c.preferred_spec.clone(),
        specs: class
            .specs
            .iter()
            .map(|s| SpecSnap { id: s.id.clone(), name: s.name.clone(), role: format!("{:?}", s.role) })
            .collect(),
        can_choose_spec: c.level >= content.balance.specs.unlock_level,
        mood: c.mood,
        activity: format!("{:?}", c.activity),
        god: c.god.as_deref().map(|g| content.gods[g].name.clone()),
        favor: c.favor,
        traits: c.traits.iter().map(|t| content.traits[t].name.clone()).collect(),
        thoughts,
        needs: c.needs.iter().map(|(n, v)| (format!("{n:?}"), *v)).collect(),
        relations,
        equipment,
        skills,
        injuries: c
            .injuries
            .iter()
            .map(|i| {
                let n = &content.injuries[&i.id].name;
                match i.days_left {
                    Some(d) => format!("{n} ({d}d)"),
                    None => format!("{n} (scar)"),
                }
            })
            .collect(),
        effects: c.effects.iter().map(|e| content.effects[&e.id].name.clone()).collect(),
        vendetta: c
            .vendetta
            .as_ref()
            .map(|v| format!("Avenge {} against {}", world.name(v.victim), content.enemies[&v.enemy].name)),
        laid_up: crate::injury::is_laid_up(world, content, id),
        doing: doing(world, content, id),
        leader_style: format!("{:?}", crate::expedition::temperament(world, content, id)),
    }
}

fn doing(world: &World, content: &ContentDb, id: CharId) -> Option<DoingSnap> {
    let c = &world.chars[id];
    if c.activity == crate::content::Activity::Expedition {
        let place = world.expedition.as_ref().map(|e| content.dungeons[&e.spec.dungeon].name.clone());
        return Some(DoingSnap {
            text: format!("Away at {}", place.unwrap_or_else(|| "an expedition".into())),
            at: None,
            pos: None,
            moving: false,
            carrying: 0,
            facing: (0.0, 1.0),
            pose: "Stand".into(),
            with: Vec::new(),
        });
    }
    let a = world.agents.get(&id)?;
    let j = a.job.as_ref()?;
    Some(DoingSnap {
        text: crate::agents::describe(world, id).unwrap_or_default(),
        at: Some(j.at),
        pos: Some(a.pos),
        moving: a.moving,
        carrying: a.carrying.iter().map(|(_, k)| k).sum(),
        facing: if a.moving || !j.arrived { (0.0, 0.0) } else { j.facing },
        pose: format!("{:?}", j.pose),
        with: crate::agents::company(world, id).iter().map(|w| w.to_u64()).collect(),
    })
}

fn slot_room(d: &crate::content::DungeonDef, slot: usize) -> usize {
    d.node_slots()[slot].0
}

/// Index of a node slot among its room's nodes.
fn slot_index(d: &crate::content::DungeonDef, slot: usize) -> usize {
    let room = slot_room(d, slot);
    d.node_slots()[..slot].iter().filter(|(r, _)| *r == room).count()
}

/// Where the k-th node of a room sits: spread along its north wall.
fn node_pos(d: &crate::content::DungeonDef, room: usize, k: usize) -> (f32, f32) {
    let r = &d.rooms[room];
    let n = r.nodes.len().max(1) as f32;
    (r.pos.0 - r.size.0 / 2.0 + (k as f32 + 1.0) * r.size.0 / (n + 1.0), r.pos.1 - r.size.1 / 2.0 + 1.5)
}

fn map_rooms(
    world: &World,
    content: &ContentDb,
    e: &crate::expedition::Expedition,
    d: &crate::content::DungeonDef,
) -> Vec<MapRoomSnap> {
    use crate::expedition::RoomState;
    let main = d.main_path(&content.enemies);
    let goal = d.goal(&content.enemies);
    let slots = d.node_slots();
    (0..d.rooms.len())
        .map(|i| {
            let r = &d.rooms[i];
            let state = e.rooms[i];
            let fighting_here = e.phase == Phase::Fighting && e.room == i;
            let waiting = matches!(state, RoomState::Unexplored | RoomState::Skipped | RoomState::Sneaked);
            let enemies = if waiting && !fighting_here {
                r.enemies
                    .iter()
                    .enumerate()
                    .map(|(slot, id)| {
                        let def = &content.enemies[id];
                        // Where the fight would put them.
                        let (x, z) = (6.0 + slot as f32 * 1.5, (slot as f32 - 1.0) * 2.5);
                        (def.name.clone(), def.boss, r.pos.0 + x, r.pos.1 + z, def.look.clone())
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let nodes = slots
                .iter()
                .enumerate()
                .filter(|(_, (room, _))| *room == i)
                .enumerate()
                .map(|(k, (slot, (_, node)))| {
                    let nd = &content.nodes[node];
                    let (x, z) = node_pos(d, i, k);
                    let ruined = world.destroyed_nodes.get(&(d.id.clone(), slot)).is_some_and(|&u| u > world.day());
                    let done =
                        state == RoomState::Cleared && !e.gather_queue.iter().any(|(s, _, _)| *s == slot) || ruined;
                    (nd.name.clone(), nd.profession.clone(), x, z, done)
                })
                .collect();
            MapRoomSnap {
                name: r.name.clone(),
                x: r.pos.0,
                z: r.pos.1,
                w: r.size.0,
                h: r.size.1,
                links: d.neighbors(i).into_iter().filter(|&j| j > i).collect(),
                state: format!("{state:?}"),
                main: main.contains(&i),
                goal: i == goal,
                enemies,
                nodes,
                cache: r.gold.1 > 0 && state != RoomState::Cleared,
            }
        })
        .collect()
}

fn expedition(world: &World, content: &ContentDb) -> Option<ExpeditionSnap> {
    let e = world.expedition.as_ref()?;
    let (pos, heading) = e.party_pos(content);
    let d = &content.dungeons[&e.spec.dungeon];
    let b = e.battle.as_ref().filter(|_| e.phase == Phase::Fighting);
    let origin = d.rooms[e.room].pos;
    let units = b
        .map(|b| {
            b.units
                .iter()
                .map(|u| UnitSnap {
                    idx: u.idx,
                    char_id: u.char_id.map(|c| c.to_u64()),
                    name: u.name.clone(),
                    enemy: u.side == Side::Enemy,
                    boss: u.boss,
                    role: format!("{:?}", u.role),
                    hp: u.hp,
                    max_hp: u.max_hp,
                    shield: u.shield,
                    x: u.pos[0] + origin.0,
                    z: u.pos[1] + origin.1,
                    state: match u.state {
                        UnitState::Fighting => "Fighting",
                        UnitState::Downed => "Downed",
                        UnitState::Dead => "Dead",
                        UnitState::Fled => "Fled",
                    }
                    .into(),
                    casting: u.cast.as_ref().filter(|c| !c.interrupted).and_then(|c| {
                        u.enemy_id.as_ref().map(|eid| content.enemies[eid].abilities[c.ability].name.clone())
                    }),
                    cast_progress: u
                        .cast
                        .as_ref()
                        .map(|c| (1.0 - (c.ends_at - b.time).max(0.0) / 3.0).clamp(0.0, 1.0))
                        .unwrap_or(0.0),
                    target: u.target,
                    look: u.enemy_id.as_ref().and_then(|e| content.enemies[e].look.clone()),
                })
                .collect()
        })
        .unwrap_or_default();
    Some(ExpeditionSnap {
        dungeon: d.id.clone(),
        dungeon_name: d.name.clone(),
        room_name: d.rooms[e.room].name.clone(),
        leader: world.name(e.leader),
        leader_temper: format!("{:?}", crate::expedition::temperament(world, content, e.leader)),
        party_x: pos.0,
        party_z: pos.1,
        heading_x: heading.0,
        heading_z: heading.1,
        party: e
            .spec
            .party
            .iter()
            .filter(|&&c| world.chars[c].is_active())
            .map(|&c| (c.to_u64(), world.chars[c].name.clone(), world.chars[c].class.clone()))
            .collect(),
        gatherer: e.gather_queue.first().filter(|_| e.phase == Phase::Gathering).map(|(slot, _, who)| {
            let p = node_pos(d, slot_room(d, *slot), slot_index(d, *slot));
            (who.to_u64(), p.0, p.1)
        }),
        map: map_rooms(world, content, e, d),
        phase: format!("{:?}", e.phase),
        time: b.map(|b| b.time).unwrap_or(0.0),
        outcome: e.outcome.map(|o| format!("{o:?}")),
        units,
        hazards: b
            .map(|b| {
                b.hazards
                    .iter()
                    .map(|h| HazardSnap {
                        name: h.name.clone(),
                        x: h.pos[0] + origin.0,
                        z: h.pos[1] + origin.1,
                        radius: h.radius,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        events: b
            .map(|b| b.events.iter().rev().take(14).rev().map(|ev| format!("[{:>5.1}s] {}", ev.t, ev.text)).collect())
            .unwrap_or_default(),
        log: e.log.clone(),
        haul: e.haul.iter().map(|(m, n)| (content.materials[m].name.clone(), *n)).collect(),
    })
}

/// Build a full snapshot. `log_limit` caps how many recent log entries are included.
pub fn snapshot(world: &World, content: &ContentDb, log_limit: usize) -> Snapshot {
    let cal = &content.balance.calendar;
    let date = crate::calendar::date(cal, world.tick);
    let today = world.day();
    let members = world.ids_where(|c| c.is_active()).into_iter().map(|id| character(world, content, id)).collect();
    let children = world
        .ids_where(|c| c.status == LifeStatus::Child)
        .into_iter()
        .map(|id| character(world, content, id))
        .collect();
    let fallen = world
        .chars
        .iter()
        .filter_map(|(id, c)| match &c.status {
            LifeStatus::Dead { day, cause } => Some(FallenSnap {
                id: id.to_u64(),
                name: c.full_name(),
                cause: cause.clone(),
                day: *day,
                funeral_held: c.funeral_held,
            }),
            _ => None,
        })
        .collect();
    let log = world
        .log
        .iter()
        .rev()
        .take(log_limit)
        .rev()
        .map(|e| LogSnap {
            seq: e.seq,
            date: crate::calendar::format(cal, e.tick),
            letter: e.letter,
            category: format!("{:?}", e.category),
            text: e.text.clone(),
        })
        .collect();
    let dungeons = content
        .dungeons
        .values()
        .map(|d| DungeonSnap {
            id: d.id.clone(),
            name: d.name.clone(),
            kind: format!("{:?}", d.kind),
            level: d.level,
            party_min: d.party.0,
            party_max: d.party.1,
            desc: d.desc.clone(),
            locked: world.lockouts.get(&d.id).is_some_and(|&day| day > today),
            rooms: {
                let main = d.main_path(&content.enemies);
                d.rooms
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        let foes = r.enemies.iter().map(|e| content.enemies[e].name.clone()).collect();
                        (r.name.clone(), foes, main.contains(&i))
                    })
                    .collect()
            },
            nodes: d
                .node_slots()
                .iter()
                .enumerate()
                .map(|(i, (_, n))| {
                    let nd = &content.nodes[n];
                    let up = world.destroyed_nodes.get(&(d.id.clone(), i)).is_none_or(|&until| until <= today);
                    (n.clone(), nd.name.clone(), content.professions[&nd.profession].name.clone(), nd.level, up)
                })
                .collect(),
        })
        .collect();
    Snapshot {
        tick: world.tick,
        date: crate::calendar::format(cal, world.tick),
        hour: date.hour,
        minute: world.minute,
        season: cal.seasons[date.season].clone(),
        guild_name: world.guild_name.clone(),
        storyteller: content.storytellers.get(&world.story.storyteller).map(|s| s.name.clone()).unwrap_or_default(),
        gold: world.gold,
        loot_policy: format!("{:?}", world.loot_policy),
        members,
        children,
        fallen,
        log,
        tide: world.tides.current.as_ref().map(|t| tide(content, t)),
        omen: world.tides.pending.as_ref().map(|t| tide(content, t)),
        stockpile: world
            .stockpile
            .iter()
            .filter(|(_, n)| **n > 0)
            .map(|(m, n)| (m.clone(), content.materials[m].name.clone(), *n))
            .collect(),
        work_orders: world
            .work_orders
            .iter()
            .map(|o| {
                let n = match o.target {
                    crate::professions::OrderTarget::Count(n) | crate::professions::OrderTarget::UntilStock(n) => n,
                };
                (o.recipe.clone(), content.recipes[&o.recipe].name.clone(), n)
            })
            .collect(),
        recipes: content
            .recipes
            .values()
            .map(|r| (r.id.clone(), r.name.clone(), content.professions[&r.profession].name.clone(), r.level))
            .collect(),
        dungeons,
        expedition: expedition(world, content),
        last_expedition_log: world.last_expedition_log.clone(),
        pending_loot: world
            .pending_loot
            .iter()
            .map(|p| PendingLootSnap {
                item: p.item.to_u64(),
                name: crate::items::display_name(content, &world.items[p.item]),
                candidates: p.candidates.iter().map(|&c| (c.to_u64(), world.chars[c].name.clone())).collect(),
            })
            .collect(),
        rivals: world.rivals.iter().map(|r| (r.name.clone(), r.strength, r.members)).collect(),
        realm_firsts: world
            .realm_firsts
            .iter()
            .map(|(b, (g, d))| (content.enemies[b].name.clone(), g.clone(), *d))
            .collect(),
        hall: hall(world, content),
    }
}

/// Opinion between two characters (for UI tooltips).
pub fn opinion(world: &World, a: u64, b: u64) -> f32 {
    relations::opinion(world, CharId::from_u64(a), CharId::from_u64(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Command, ExpeditionCommand, NewGame, Sim};
    use std::sync::Arc;

    #[test]
    fn snapshot_and_commands_roundtrip_through_json() {
        let content = Arc::new(ContentDb::builtin());
        let mut sim = Sim::new(content.clone(), &NewGame { seed: 2, level_range: (16, 18), ..Default::default() });
        sim.run_days(3);
        let snap = snapshot(&sim.world, &content, 50);
        let json = serde_json::to_string(&snap).unwrap();
        let back: Snapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(back.members.len(), snap.members.len());
        assert!(!back.dungeons.is_empty());

        // A command as the engine would send it.
        let who = snap.members[0].id;
        let spec = &snap.members[0].specs[0].id;
        let cmd: Command =
            serde_json::from_str(&format!(r#"{{"type":"SetSpec","who":{who},"spec":"{spec}"}}"#)).unwrap();
        sim.apply(cmd).unwrap();

        let party: Vec<u64> = snap.members.iter().take(5).map(|m| m.id).collect();
        let exp = Command::StartExpedition {
            spec: ExpeditionCommand {
                dungeon: "ember_mines".into(),
                party,
                interrupter: None,
                cooldowns_at: None,
                gatherers: Default::default(),
                leader: None,
            },
        };
        let json = serde_json::to_string(&exp).unwrap();
        sim.apply(serde_json::from_str(&json).unwrap()).unwrap();
        for _ in 0..20 {
            sim.step_expedition();
        }
        let s = snapshot(&sim.world, &content, 10);
        let e = s.expedition.expect("expedition in progress");
        assert_eq!(e.map.len(), content.dungeons["ember_mines"].rooms.len());
        assert!(e.units.iter().any(|u| u.enemy) || e.map.iter().any(|r| !r.enemies.is_empty()), "{:?}", e.log);
    }
}
