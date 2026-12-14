//! The hall's furniture and the spots on it where people can be: beds, seats (window seats
//! too), altars, dummies, crafting stations, the hearth, cribs. `agents` picks among them.

use serde::{Deserialize, Serialize};

use crate::character::CharId;
use crate::content::{ContentDb, FurnitureKind, TraitFlag};
use crate::hall::Room;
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
pub(crate) fn mix(a: u64, b: u64) -> u64 {
    let mut z = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub(crate) fn frac(h: u64, shift: u32) -> f32 {
    ((h >> shift) % 1000) as f32 / 1000.0
}

/// A loose standing spot inside a room (or outside the gate when there is no room).
pub(crate) fn loose(content: &ContentDb, room: Option<&Room>, who: CharId, salt: u64) -> (f32, f32) {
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

pub(crate) fn has_flag(world: &World, content: &ContentDb, who: CharId, flag: TraitFlag) -> bool {
    world.chars[who].traits.iter().any(|t| content.trait_has_flag(t, flag))
}

pub(crate) fn room_by_id(world: &World, id: u32) -> Option<&Room> {
    world.rooms.iter().find(|r| r.id == id)
}

pub(crate) fn room_name(content: &ContentDb, r: &Room) -> String {
    r.tier_def(content).name.to_lowercase()
}

pub(crate) fn names(world: &World, ids: &[CharId]) -> String {
    let n: Vec<String> = ids.iter().map(|&i| world.name(i)).collect();
    match n.len() {
        0 => String::new(),
        1 => n[0].clone(),
        _ => format!("{} and {}", n[..n.len() - 1].join(", "), n[n.len() - 1]),
    }
}
