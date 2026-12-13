//! Where people are and what they are doing at home, hour by hour: beds, seats at meals
//! (and how they feel about who they sat with), altars, dummies, crafting stations and the
//! wilds around the hall. Presentation reads `World::doing`; the rules here also feed back
//! into the sim (eating less when upset at the table, sleeping badly on the floor).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::character::CharId;
use crate::content::{Activity, ContentDb, FurnitureKind, TraitFlag};
use crate::hall::Room;
use crate::ids::thought as th;
use crate::relations::{change_opinion, opinion, partner};
use crate::world::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pose {
    Stand,
    Sit,
    Lie,
    Kneel,
    Work,
    Fight,
    Gather,
}

/// What a character is doing this hour, and where.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Doing {
    pub text: String,
    /// Grid position in cells (the wilds lie outside the plot). None = away from the hall.
    pub at: Option<(f32, f32)>,
    pub facing: (f32, f32),
    pub pose: Pose,
    pub with: Vec<CharId>,
    /// Multiplier on what this hour's activity restores (floor sleep, upset at the table).
    pub restore_mult: f32,
}

impl Doing {
    fn new(text: impl Into<String>, at: (f32, f32), facing: (f32, f32), pose: Pose) -> Doing {
        Doing { text: text.into(), at: Some(at), facing, pose, with: Vec::new(), restore_mult: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Sleep,
    Seat,
    Kneel,
    Work,
    Train,
    Hearth,
    Child,
}

/// A placed piece of furniture, in grid cells.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Piece {
    pub kind: FurnitureKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Somewhere a person can be: a bed, a seat, a station...
#[derive(Debug, Clone)]
pub struct Spot {
    pub room: u32,
    /// Index of the piece in `pieces(room)`.
    pub piece: usize,
    pub x: f32,
    pub y: f32,
    pub facing: (f32, f32),
    pub use_: Use,
    pub window: bool,
    pub professions: Vec<String>,
}

pub fn footprint(kind: FurnitureKind) -> (f32, f32) {
    use FurnitureKind::*;
    match kind {
        Bed => (1.0, 2.0),
        Table | Altar | Workbench => (2.0, 1.0),
        Bench | Shelf => (2.0, 0.5),
        Anvil | Stove | Cauldron | Crate => (1.0, 1.0),
        Dummy => (0.6, 0.6),
        Hearth => (2.0, 2.0),
        Crib => (1.0, 1.4),
    }
}

/// Spots on a piece: (offset from its corner, facing, use).
/// (offset from the piece's corner, facing, use)
type SpotOffset = ((f32, f32), (f32, f32), Use);

fn spot_offsets(kind: FurnitureKind) -> Vec<SpotOffset> {
    use FurnitureKind::*;
    const N: (f32, f32) = (0.0, -1.0);
    const S: (f32, f32) = (0.0, 1.0);
    match kind {
        Bed => vec![((0.5, 1.0), S, Use::Sleep)],
        Table => vec![
            ((0.5, -0.35), S, Use::Seat),
            ((1.5, -0.35), S, Use::Seat),
            ((0.5, 1.35), N, Use::Seat),
            ((1.5, 1.35), N, Use::Seat),
        ],
        Bench => vec![((0.5, 0.25), N, Use::Seat), ((1.5, 0.25), N, Use::Seat)],
        Altar => [0.3, 1.0, 1.7].iter().map(|&x| ((x, 1.8), N, Use::Kneel)).collect(),
        Anvil | Stove | Cauldron => vec![((0.5, 1.45), N, Use::Work)],
        Workbench => vec![((1.0, 1.45), N, Use::Work)],
        Dummy => vec![((0.3, 1.5), N, Use::Train)],
        Hearth => [20.0f32, 55.0, 90.0, 125.0, 160.0]
            .iter()
            .map(|deg| {
                let (s, c) = deg.to_radians().sin_cos();
                ((1.0 + 1.7 * c, 1.0 + 1.7 * s), (-c, -s), Use::Hearth)
            })
            .collect(),
        Crib => vec![((0.5, 0.7), S, Use::Child)],
        Crate | Shelf => Vec::new(),
    }
}

/// The furniture of a room, placed in grid cells, with the professions worked at each piece.
pub fn pieces<'a>(content: &'a ContentDb, room: &Room) -> Vec<(Piece, &'a [String])> {
    let mut out = Vec::new();
    for f in &room.def(content).furniture {
        let (w, h) = footprint(f.kind);
        for i in 0..f.count {
            let x = room.x as f32 + f.at.0 + f.step.0 * i as f32;
            let y = room.y as f32 + f.at.1 + f.step.1 * i as f32;
            out.push((Piece { kind: f.kind, x, y, w, h }, f.professions.as_slice()));
        }
    }
    out
}

/// Every spot in the hall.
pub fn spots(world: &World, content: &ContentDb) -> Vec<Spot> {
    let mut out = Vec::new();
    for room in &world.rooms {
        let (rw, _) = room.def(content).size;
        for (i, (p, profs)) in pieces(content, room).into_iter().enumerate() {
            for ((dx, dy), facing, use_) in spot_offsets(p.kind) {
                let (x, y) = (p.x + dx, p.y + dy);
                let (lx, ly) = (x - room.x as f32, y - room.y as f32);
                // Windows are on the north, west and east walls.
                let window = lx < 0.8 || lx > rw as f32 - 0.8 || ly < 0.8;
                out.push(Spot { room: room.id, piece: i, x, y, facing, use_, window, professions: profs.to_vec() });
            }
        }
    }
    out
}

/// Deterministic hash, so placement doesn't consume the world RNG.
fn mix(a: u64, b: u64) -> u64 {
    let mut z = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn frac(h: u64, shift: u32) -> f32 {
    ((h >> shift) % 1000) as f32 / 1000.0
}

/// A loose standing spot inside a room (or outside the gate when there is no room).
fn loose(content: &ContentDb, room: Option<&Room>, who: CharId, salt: u64) -> (f32, f32) {
    let h = mix(who.to_u64(), salt);
    match room {
        Some(r) => {
            let (w, hgt) = r.def(content).size;
            (r.x as f32 + 0.8 + frac(h, 0) * (w as f32 - 1.6), r.y as f32 + 0.8 + frac(h, 20) * (hgt as f32 - 1.6))
        }
        None => {
            let (gw, gh) = content.hall_grid;
            (gw as f32 / 2.0 - 3.0 + frac(h, 0) * 6.0, gh as f32 + 1.0 + frac(h, 20) * 2.0)
        }
    }
}

fn has_flag(world: &World, content: &ContentDb, who: CharId, flag: TraitFlag) -> bool {
    world.chars[who].traits.iter().any(|t| content.trait_has_flag(t, flag))
}

fn room_by_id(world: &World, id: u32) -> Option<&Room> {
    world.rooms.iter().find(|r| r.id == id)
}

fn room_name(content: &ContentDb, r: &Room) -> String {
    r.tier_def(content).name.to_lowercase()
}

fn names(world: &World, ids: &[CharId]) -> String {
    let n: Vec<String> = ids.iter().map(|&i| world.name(i)).collect();
    match n.len() {
        0 => String::new(),
        1 => n[0].clone(),
        _ => format!("{} and {}", n[..n.len() - 1].join(", "), n[n.len() - 1]),
    }
}

struct Board {
    spots: Vec<Spot>,
    taken: Vec<bool>,
}

impl Board {
    /// First free spot of the given uses in rooms serving `activity`.
    fn take(&mut self, world: &World, content: &ContentDb, activity: Activity, uses: &[Use]) -> Option<usize> {
        let i = (0..self.spots.len()).find(|&i| {
            let s = &self.spots[i];
            !self.taken[i]
                && uses.contains(&s.use_)
                && room_by_id(world, s.room).is_some_and(|r| r.def(content).activities.contains(&activity))
        })?;
        self.taken[i] = true;
        Some(i)
    }
}

/// Decide where everyone at home is this hour (after the schedule set their activities).
/// Work is placed later, once `work_hour` says what each worker actually did.
pub fn assign(world: &mut World, content: &ContentDb) {
    world.doing.clear();
    let mut board = Board { spots: spots(world, content), taken: Vec::new() };
    board.taken = vec![false; board.spots.len()];
    let mut groups: BTreeMap<Activity, Vec<CharId>> = BTreeMap::new();
    for id in world.active_ids() {
        groups.entry(world.chars[id].activity).or_default().push(id);
    }
    for ids in groups.values_mut() {
        ids.sort_by_key(|&id| (world.chars[id].joined_day, id.to_u64()));
    }
    for (activity, ids) in &groups {
        match activity {
            Activity::Eat => dine(world, content, ids, &mut board),
            Activity::Sleep | Activity::Recovering => sleep(world, content, *activity, ids, &mut board),
            Activity::Work | Activity::Expedition => {}
            _ => {
                for &id in ids {
                    let d = place_other(world, content, *activity, id, &mut board);
                    world.doing.insert(id, d);
                }
            }
        }
    }
    for id in world.ids_where(|c| c.status == crate::character::LifeStatus::Child) {
        let d = match board.spots.iter().position(|s| s.use_ == Use::Child) {
            Some(i) if !board.taken[i] => {
                board.taken[i] = true;
                let s = &board.spots[i];
                let night = content.balance.schedule[(world.tick % 24) as usize] == Activity::Sleep;
                if night {
                    Doing::new("Asleep in the nursery", (s.x, s.y), s.facing, Pose::Lie)
                } else {
                    Doing::new("Playing in the nursery", (s.x, s.y + 0.6), s.facing, Pose::Stand)
                }
            }
            _ => {
                let nursery = world.rooms.iter().find(|r| r.kind == "nursery");
                Doing::new("Playing", loose(content, nursery, id, world.tick / 4), (0.0, 1.0), Pose::Stand)
            }
        };
        world.doing.insert(id, d);
    }
}

fn sleep(world: &mut World, content: &ContentDb, activity: Activity, ids: &[CharId], board: &mut Board) {
    let floor_mult = content.balance.places.floor_rest_mult;
    for &id in ids {
        let d = match board.take(world, content, activity, &[Use::Sleep]) {
            Some(i) => {
                let s = &board.spots[i];
                let r = room_by_id(world, s.room).expect("spot room");
                let text = if activity == Activity::Sleep {
                    format!("Asleep in the {}", room_name(content, r))
                } else {
                    format!("Recovering in the {}", room_name(content, r))
                };
                Doing::new(text, (s.x, s.y), s.facing, Pose::Lie)
            }
            None => {
                let room = crate::hall::room_for(world, content, activity);
                let at = loose(content, room, id, 7);
                let mut d = Doing::new("Sleeping on the floor: no free bed", at, (0.0, 1.0), Pose::Lie);
                if room.is_some() && activity == Activity::Sleep {
                    d.restore_mult = floor_mult;
                    world.add_thought(content, id, th::SLEPT_ON_FLOOR, None);
                }
                d
            }
        };
        world.doing.insert(id, d);
    }
}

/// Meals: everyone picks the best free seat (company they like, a window if they want one,
/// solitude for loners), in an order that changes every meal. Then they react to how it went.
fn dine(world: &mut World, content: &ContentDb, ids: &[CharId], board: &mut Board) {
    let bal = content.balance.places.clone();
    let social = content.balance.social.clone();
    let mut order = ids.to_vec();
    order.sort_by_key(|&d| mix(d.to_u64(), world.tick));
    let mut seat_of: BTreeMap<CharId, usize> = BTreeMap::new();
    let mut table: BTreeMap<(u32, usize), Vec<CharId>> = BTreeMap::new();
    for &d in &order {
        let wants_window = has_flag(world, content, d, TraitFlag::WantsWindowSeat);
        let loner = has_flag(world, content, d, TraitFlag::Loner);
        let best = (0..board.spots.len())
            .filter(|&i| {
                let s = &board.spots[i];
                !board.taken[i]
                    && s.use_ == Use::Seat
                    && room_by_id(world, s.room).is_some_and(|r| r.def(content).activities.contains(&Activity::Eat))
            })
            .map(|i| {
                let s = &board.spots[i];
                let mates = table.get(&(s.room, s.piece)).map(Vec::as_slice).unwrap_or(&[]);
                let mut score: f32 = mates
                    .iter()
                    .map(|&m| {
                        // Loners keep to themselves, and others leave them be unless they're friends.
                        let mate_loner = has_flag(world, content, m, TraitFlag::Loner)
                            && opinion(world, d, m) < social.friend_threshold;
                        if loner || mate_loner {
                            -bal.loner_crowd_penalty
                        } else {
                            opinion(world, d, m) / 100.0 * bal.company_weight
                        }
                    })
                    .sum();
                if wants_window && s.window {
                    score += bal.window_weight;
                }
                (i, score)
            })
            .fold(None::<(usize, f32)>, |acc, (i, sc)| match acc {
                Some((_, best)) if best >= sc => acc,
                _ => Some((i, sc)),
            });
        if let Some((i, _)) = best {
            board.taken[i] = true;
            seat_of.insert(d, i);
            let s = &board.spots[i];
            table.entry((s.room, s.piece)).or_default().push(d);
        }
    }
    for &d in ids {
        let wants_window = has_flag(world, content, d, TraitFlag::WantsWindowSeat);
        let loner = has_flag(world, content, d, TraitFlag::Loner);
        let Some(&i) = seat_of.get(&d) else {
            let room = crate::hall::room_for(world, content, Activity::Eat);
            let mut doing = Doing::new("Eating standing up", loose(content, room, d, 11), (0.0, -1.0), Pose::Stand);
            if room.is_some() {
                world.add_thought(content, d, th::ATE_STANDING, None);
                doing.restore_mult = bal.upset_eat_mult;
            }
            world.doing.insert(d, doing);
            continue;
        };
        let s = board.spots[i].clone();
        let mates: Vec<CharId> = table[&(s.room, s.piece)].iter().copied().filter(|&m| m != d).collect();
        let favorite = partner(world, d).filter(|p| ids.contains(p)).or_else(|| {
            ids.iter()
                .copied()
                .filter(|&o| o != d && opinion(world, d, o) >= social.friend_threshold)
                .max_by(|&a, &b| opinion(world, d, a).total_cmp(&opinion(world, d, b)))
        });
        let mut upset = false;
        if let Some(f) = favorite {
            if mates.contains(&f) {
                world.add_thought(content, d, th::DINED_WITH, Some(f));
            } else {
                world.add_thought(content, d, th::COULDNT_SIT_WITH, Some(f));
                upset = true;
            }
        }
        if wants_window {
            if s.window {
                world.add_thought(content, d, th::WINDOW_SEAT, None);
            } else {
                world.add_thought(content, d, th::NO_WINDOW_SEAT, None);
                upset = true;
            }
        }
        let rival = mates
            .iter()
            .copied()
            .filter(|&m| opinion(world, d, m) <= social.rival_threshold)
            .min_by(|&a, &b| opinion(world, d, a).total_cmp(&opinion(world, d, b)));
        if let Some(r) = rival {
            world.add_thought(content, d, th::ATE_BESIDE_RIVAL, Some(r));
            upset = true;
        }
        if loner {
            if mates.is_empty() {
                world.add_thought(content, d, th::ATE_IN_PEACE, None);
            } else {
                world.add_thought(content, d, th::CROWDED_TABLE, None);
                upset = true;
            }
        }
        for &m in &mates {
            if opinion(world, d, m) > social.rival_threshold {
                change_opinion(world, content, d, m, bal.table_chat_opinion);
            }
        }
        let mut text =
            if mates.is_empty() { "Eating alone".to_string() } else { format!("Eating with {}", names(world, &mates)) };
        if s.window {
            text.push_str(" by the window");
        }

        let food_low =
            content.balance.needs.iter().find(|n| n.need == crate::content::Need::Food).map_or(0.0, |n| n.low);
        let hungry = world.chars[d].need(crate::content::Need::Food) < food_low;
        if upset && !hungry {
            text.push_str(", picking at the food");
        }
        let mut doing = Doing::new(text, (s.x, s.y), s.facing, Pose::Sit);
        doing.with = mates;
        // Picking at the food, unless hunger wins.
        doing.restore_mult = if upset && !hungry { bal.upset_eat_mult } else { 1.0 };
        world.doing.insert(d, doing);
    }
}

fn place_other(world: &World, content: &ContentDb, activity: Activity, id: CharId, board: &mut Board) -> Doing {
    let room = crate::hall::room_for(world, content, activity);
    let here = room.map(|r| room_name(content, r)).unwrap_or_else(|| "yard".into());
    let seat =
        |board: &mut Board, uses: &[Use]| board.take(world, content, activity, uses).map(|i| board.spots[i].clone());
    match activity {
        Activity::Pray => {
            let god = world.chars[id].god.as_ref().map(|g| content.gods[g].name.clone());
            let text = match god {
                Some(g) => format!("Praying to {g}"),
                None => format!("Sitting quietly in the {here}"),
            };
            match seat(board, &[Use::Kneel]) {
                Some(s) => Doing::new(text, (s.x, s.y), s.facing, Pose::Kneel),
                None => match seat(board, &[Use::Seat]) {
                    Some(s) => Doing::new(text, (s.x, s.y), s.facing, Pose::Sit),
                    None => Doing::new(text, loose(content, room, id, 3), (0.0, -1.0), Pose::Kneel),
                },
            }
        }
        Activity::Train => match seat(board, &[Use::Train]) {
            Some(s) => Doing::new("Drilling at the dummies", (s.x, s.y), s.facing, Pose::Fight),
            None => {
                let at = loose(content, room, id, 5);
                Doing::new("Sparring in the yard", at, (1.0, 0.0), Pose::Fight)
            }
        },
        Activity::Leisure
            if frac(mix(id.to_u64() ^ 0x5EED, world.tick), 0) < content.balance.places.leisure_outdoor_chance =>
        {
            let sites = &content.wilds;
            if sites.is_empty() {
                return Doing::new("Taking a walk", loose(content, None, id, 9), (0.0, 1.0), Pose::Stand);
            }
            let h = mix(id.to_u64(), world.tick);
            let site = &sites[(h % sites.len() as u64) as usize];
            let at = (site.pos.0 + frac(h, 8) * 4.0 - 2.0, site.pos.1 + frac(h, 28) * 4.0 - 2.0);
            Doing::new(format!("Strolling by the {}", site.name.to_lowercase()), at, (0.0, 1.0), Pose::Stand)
        }
        Activity::Socialize | Activity::Leisure => {
            let text = if activity == Activity::Socialize {
                format!("Spending the evening in the {here}")
            } else {
                format!("Relaxing in the {here}")
            };
            let uses: &[Use] =
                if activity == Activity::Leisure { &[Use::Hearth, Use::Seat] } else { &[Use::Seat, Use::Hearth] };
            match seat(board, uses) {
                Some(s) if s.use_ == Use::Hearth => {
                    Doing::new(format!("Warming up by the hearth in the {here}"), (s.x, s.y), s.facing, Pose::Stand)
                }
                Some(s) => Doing::new(text, (s.x, s.y), s.facing, Pose::Sit),
                None => Doing::new(text, loose(content, room, id, 13), (0.0, 1.0), Pose::Stand),
            }
        }
        Activity::Sulking => {
            let barracks = world.rooms.iter().find(|r| r.def(content).activities.contains(&Activity::Sleep));
            Doing::new("Sulking alone", loose(content, barracks, id, 17), (0.0, -1.0), Pose::Sit)
        }
        _ => Doing::new(format!("{activity:?}"), loose(content, room, id, 19), (0.0, 1.0), Pose::Stand),
    }
}

/// After `work_hour`: put a worker at a free station, out in the wilds, or doing chores.
pub fn place_worker(world: &mut World, content: &ContentDb, who: CharId, done: &crate::professions::WorkDone) {
    use crate::professions::WorkDone;
    let occupied = |world: &World, x: f32, y: f32| {
        world.doing.values().any(|d| d.at.is_some_and(|(ax, ay)| (ax - x).abs() < 0.05 && (ay - y).abs() < 0.05))
    };
    let station = |world: &World, prof: &str| {
        spots(world, content)
            .into_iter()
            .find(|s| s.use_ == Use::Work && s.professions.iter().any(|p| p == prof) && !occupied(world, s.x, s.y))
    };
    let d = match done {
        WorkDone::Crafting { recipe, finished } => {
            let r = &content.recipes[recipe];
            let text = if *finished { format!("Finished: {}", r.name) } else { format!("Making {}", r.name) };
            match station(world, &r.profession) {
                Some(s) => Doing::new(text, (s.x, s.y), s.facing, Pose::Work),
                None => Doing::new(text, loose(content, None, who, 23), (0.0, -1.0), Pose::Work),
            }
        }
        WorkDone::Repairing => match station(world, "blacksmithing") {
            Some(s) => Doing::new("Repairing the guild's gear", (s.x, s.y), s.facing, Pose::Work),
            None => Doing::new("Repairing the guild's gear", loose(content, None, who, 29), (0.0, -1.0), Pose::Work),
        },
        WorkDone::Gathering { site, got } => {
            let s = &content.wilds[*site];
            let h = mix(who.to_u64(), *site as u64);
            let at = (s.pos.0 + frac(h, 4) * 3.0 - 1.5, s.pos.1 + frac(h, 24) * 3.0 - 1.5);
            let mut text = format!("{} at the {}", s.verb, s.name.to_lowercase());
            if !got.is_empty() {
                text.push_str(&format!(": {got}"));
            }
            Doing::new(text, at, (0.0, 1.0), Pose::Gather)
        }
        WorkDone::Chores => {
            let store = world.rooms.iter().find(|r| r.tier_def(content).capacity > 0);
            Doing::new("Doing chores", loose(content, store, who, world.tick / 3), (0.0, 1.0), Pose::Work)
        }
    };
    world.doing.insert(who, d);
}

/// Two people talking (or arguing) during the evening: the second walks over to the first.
pub fn note_interaction(world: &mut World, a: CharId, b: CharId, verb: &str) {
    let Some(at) = world.doing.get(&a).and_then(|d| d.at) else { return };
    let (na, nb) = (world.name(a), world.name(b));
    if let Some(d) = world.doing.get_mut(&a) {
        d.text = format!("{verb} with {nb}");
        d.with = vec![b];
        d.facing = (1.0, 0.0);
    }
    if let Some(d) = world.doing.get_mut(&b) {
        d.text = format!("{verb} with {na}");
        d.with = vec![a];
        d.at = Some((at.0 + 0.8, at.1));
        d.facing = (-1.0, 0.0);
        d.pose = Pose::Stand;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{NewGame, Sim};

    fn sim() -> Sim {
        Sim::new(ContentDb::builtin().into(), &NewGame { seed: 5, ..NewGame::default() })
    }

    #[test]
    fn everyone_at_home_has_a_place_and_meals_seat_people() {
        let mut s = sim();
        // Run to the morning meal (hour 7).
        while s.world.tick % 24 != 7 {
            s.tick();
        }
        let members = s.world.active_ids();
        assert!(members.iter().all(|id| s.world.doing.get(id).is_some_and(|d| d.at.is_some())));
        let seated = members.iter().filter(|id| s.world.doing[id].pose == Pose::Sit).count();
        assert!(seated >= 12.min(members.len()), "seated {seated}");
        // Nobody shares a seat.
        let mut at: Vec<(i32, i32)> = members
            .iter()
            .map(|id| s.world.doing[id].at.unwrap())
            .map(|(x, y)| ((x * 100.0) as i32, (y * 100.0) as i32))
            .collect();
        at.sort();
        at.dedup();
        assert_eq!(at.len(), members.len());
    }

    #[test]
    fn window_lovers_react_to_their_seat_and_friends_want_to_sit_together() {
        let content = std::sync::Arc::new(ContentDb::builtin());
        let mut s = Sim::new(content.clone(), &NewGame { seed: 9, ..NewGame::default() });
        let ids = s.world.active_ids();
        let (a, b) = (ids[0], ids[1]);
        s.world.chars[a].traits.push("daydreamer".into());
        crate::relations::change_opinion(&mut s.world, &content, a, b, 90.0);
        while s.world.tick % 24 != 7 {
            s.tick();
        }
        let t = &s.world.chars[a].thoughts;
        assert!(t.iter().any(|t| t.id == th::WINDOW_SEAT || t.id == th::NO_WINDOW_SEAT));
        assert!(t.iter().any(|t| (t.id == th::DINED_WITH || t.id == th::COULDNT_SIT_WITH) && t.other == Some(b)));
    }

    #[test]
    fn too_few_beds_means_the_floor() {
        let content = std::sync::Arc::new(ContentDb::builtin());
        let mut s = Sim::new(content.clone(), &NewGame { seed: 3, guild_size: 18, ..NewGame::default() });
        while s.world.tick % 24 != 2 {
            s.tick();
        }
        let floor = s.world.active_ids().iter().filter(|id| s.world.doing[id].restore_mult < 1.0).count();
        assert!(floor >= 4, "beds are 14, guild is 18: {floor} on the floor");
    }
}
