//! Walking around the hall: a half-cell grid over the plot and the wilds, blocked by furniture
//! and by room walls (rooms have walls on the north, west and east sides; the south is open),
//! with A* and line-of-sight smoothing. Rebuilt when the rooms change.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::content::ContentDb;
use crate::world::World;

const RES: f32 = 0.5; // cells per grid square (half a hall cell)
const MARGIN: f32 = 4.0;

#[derive(Debug, Default)]
pub struct Nav {
    key: u64,
    x0: f32,
    y0: f32,
    w: i32,
    h: i32,
    blocked: Vec<bool>,
    /// A wall between square i and its east neighbour.
    wall_e: Vec<bool>,
    /// A wall between square i and its south neighbour.
    wall_s: Vec<bool>,
    /// Per square, bit k set = you can step to neighbour DIRS[k].
    moves: Vec<u8>,
    /// (start square, goal square) -> waypoints. Daily routines repeat the same trips.
    cache: std::sync::Mutex<PathCache>,
}

type PathCache = std::collections::BTreeMap<(u32, u32), Vec<(f32, f32)>>;
const CACHE_MAX: usize = 50_000;
const DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

/// Fingerprint of the room layout, to know when the grid is stale.
fn layout_key(world: &World) -> u64 {
    let mut k: u64 = 0xcbf2_9ce4_8422_2325;
    for r in &world.rooms {
        for v in [r.id as i64, r.x as i64, r.y as i64, r.tier as i64, r.kind.len() as i64] {
            k = (k ^ v as u64).wrapping_mul(0x100_0000_01b3);
        }
        for b in r.kind.bytes() {
            k = (k ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    k
}

/// The grid for the current layout (cached on the world).
pub fn nav(world: &mut World, content: &ContentDb) -> std::sync::Arc<Nav> {
    let key = layout_key(world);
    if let Some(n) = &world.nav
        && n.key == key
    {
        return n.clone();
    }
    let n = std::sync::Arc::new(Nav::build(world, content, key));
    world.nav = Some(n.clone());
    n
}

impl Nav {
    fn build(world: &World, content: &ContentDb, key: u64) -> Nav {
        let (gw, gh) = content.hall_grid;
        let (mut lo, mut hi) = ((0.0f32, 0.0f32), (gw as f32, gh as f32 + 4.0));
        for s in &content.wilds {
            lo = (lo.0.min(s.pos.0), lo.1.min(s.pos.1));
            hi = (hi.0.max(s.pos.0), hi.1.max(s.pos.1));
        }
        let (x0, y0) = (lo.0 - MARGIN, lo.1 - MARGIN);
        let w = ((hi.0 + MARGIN - x0) / RES).ceil() as i32;
        let h = ((hi.1 + MARGIN - y0) / RES).ceil() as i32;
        let n = (w * h) as usize;
        let mut nav = Nav {
            key,
            x0,
            y0,
            w,
            h,
            blocked: vec![false; n],
            wall_e: vec![false; n],
            wall_s: vec![false; n],
            moves: Vec::new(),
            cache: Default::default(),
        };
        for room in &world.rooms {
            for (p, _) in crate::places::pieces(content, room) {
                for i in 0..n as i32 {
                    let (cx, cy) = nav.center(i % w, i / w);
                    if cx > p.x && cx < p.x + p.w && cy > p.y && cy < p.y + p.h {
                        nav.blocked[i as usize] = true;
                    }
                }
            }
            let (rw, rh) = room.def(content).size;
            let (rx, ry) = (room.x as f32, room.y as f32);
            let (ex, sy) = (rx + rw as f32, ry + rh as f32);
            let half_door = content.hall_door / 2.0;
            let (mid_x, mid_y) = (rx + rw as f32 / 2.0, ry + rh as f32 / 2.0);
            for gy in 0..h {
                for gx in 0..w {
                    let (cx, cy) = nav.center(gx, gy);
                    let i = (gy * w + gx) as usize;
                    // west and east walls: crossing x = rx or x = ex within the room's rows,
                    // except through the doorway
                    if cy > ry
                        && cy < sy
                        && (cy - mid_y).abs() > half_door
                        && [rx, ex].iter().any(|&x| cx < x && cx + RES > x)
                    {
                        nav.wall_e[i] = true;
                    }
                    // north wall: crossing y = ry within the room's columns
                    if cx > rx && cx < ex && (cx - mid_x).abs() > half_door && cy < ry && cy + RES > ry {
                        nav.wall_s[i] = true;
                    }
                }
            }
        }
        nav.moves = (0..n as i32)
            .map(|i| {
                let c = (i % w, i / w);
                DIRS.iter()
                    .enumerate()
                    .filter(|(_, (dx, dy))| nav.step_ok(c, (c.0 + dx, c.1 + dy)))
                    .fold(0u8, |m, (k, _)| m | 1 << k)
            })
            .collect();
        nav
    }

    fn center(&self, gx: i32, gy: i32) -> (f32, f32) {
        (self.x0 + (gx as f32 + 0.5) * RES, self.y0 + (gy as f32 + 0.5) * RES)
    }

    fn square(&self, p: (f32, f32)) -> (i32, i32) {
        let gx = ((p.0 - self.x0) / RES).floor() as i32;
        let gy = ((p.1 - self.y0) / RES).floor() as i32;
        (gx.clamp(0, self.w - 1), gy.clamp(0, self.h - 1))
    }

    fn idx(&self, g: (i32, i32)) -> usize {
        (g.1 * self.w + g.0) as usize
    }

    fn inside(&self, g: (i32, i32)) -> bool {
        g.0 >= 0 && g.1 >= 0 && g.0 < self.w && g.1 < self.h
    }

    fn free(&self, g: (i32, i32)) -> bool {
        self.inside(g) && !self.blocked[self.idx(g)]
    }

    /// Can you step between two orthogonal neighbours without crossing a wall?
    fn open_ortho(&self, a: (i32, i32), b: (i32, i32)) -> bool {
        if b.0 == a.0 + 1 {
            !self.wall_e[self.idx(a)]
        } else if b.0 == a.0 - 1 {
            !self.wall_e[self.idx(b)]
        } else if b.1 == a.1 + 1 {
            !self.wall_s[self.idx(a)]
        } else {
            !self.wall_s[self.idx(b)]
        }
    }

    /// One step to a neighbour (diagonals may not cut corners).
    fn step_ok(&self, a: (i32, i32), b: (i32, i32)) -> bool {
        if !self.free(b) {
            return false;
        }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        if dx == 0 || dy == 0 {
            return self.open_ortho(a, b);
        }
        let (h, v) = ((a.0 + dx, a.1), (a.0, a.1 + dy));
        self.free(h)
            && self.free(v)
            && self.open_ortho(a, h)
            && self.open_ortho(h, b)
            && self.open_ortho(a, v)
            && self.open_ortho(v, b)
    }

    /// Nearest walkable square to a point (beds and the like sit inside furniture).
    fn nearest_free(&self, p: (f32, f32)) -> (i32, i32) {
        let g = self.square(p);
        if self.free(g) {
            return g;
        }
        for r in 1..8 {
            let mut best: Option<((i32, i32), f32)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    let c = (g.0 + dx, g.1 + dy);
                    if (dx.abs() == r || dy.abs() == r) && self.free(c) {
                        let (cx, cy) = self.center(c.0, c.1);
                        let d = (cx - p.0).powi(2) + (cy - p.1).powi(2);
                        if best.is_none_or(|(_, bd)| d < bd) {
                            best = Some((c, d));
                        }
                    }
                }
            }
            if let Some((c, _)) = best {
                return c;
            }
        }
        g
    }

    /// Straight walk from square a to square b without crossing walls or furniture.
    fn line_clear(&self, a: (i32, i32), b: (i32, i32)) -> bool {
        let (pa, pb) = (self.center(a.0, a.1), self.center(b.0, b.1));
        let len = ((pb.0 - pa.0).powi(2) + (pb.1 - pa.1).powi(2)).sqrt();
        let n = (len / (RES * 0.25)).ceil().max(1.0) as i32;
        let mut cur = a;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let s = self.square((pa.0 + (pb.0 - pa.0) * t, pa.1 + (pb.1 - pa.1) * t));
            if s != cur {
                if (s.0 - cur.0).abs() > 1 || (s.1 - cur.1).abs() > 1 || !self.step_ok(cur, s) {
                    return false;
                }
                cur = s;
            }
        }
        true
    }

    /// Waypoints from `from` to `to` (excluding `from`, ending exactly at `to`). If there is
    /// no way through, a straight line.
    pub fn path(&self, from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
        let (s, g) = (self.nearest_free(from), self.nearest_free(to));
        if s == g {
            return vec![to];
        }
        let key = (self.idx(s) as u32, self.idx(g) as u32);
        let mut cache = self.cache.lock().expect("nav cache");
        let mut out = match cache.get(&key) {
            Some(p) => p.clone(),
            None => {
                let p = self.search(s, g);
                if cache.len() >= CACHE_MAX {
                    cache.clear();
                }
                cache.insert(key, p.clone());
                p
            }
        };
        match out.last_mut() {
            Some(last) => *last = to,
            None => out.push(to),
        }
        out
    }

    /// A* from square s to square g, string-pulled; ends at g's centre (empty = no way).
    fn search(&self, s: (i32, i32), g: (i32, i32)) -> Vec<(f32, f32)> {
        let n = self.blocked.len();
        let mut cost = vec![f32::INFINITY; n];
        let mut prev = vec![u32::MAX; n];
        let mut open = BinaryHeap::new();
        let heur = |c: (i32, i32)| {
            let (dx, dy) = ((c.0 - g.0).abs() as f32, (c.1 - g.1).abs() as f32);
            // weighted A*: far fewer expansions; the smoothing hides the small detours
            1.5 * (dx.max(dy) + (std::f32::consts::SQRT_2 - 1.0) * dx.min(dy))
        };
        cost[self.idx(s)] = 0.0;
        open.push(Reverse(((heur(s) * 1000.0) as u32, self.idx(s) as u32)));
        let mut found = false;
        while let Some(Reverse((_, i))) = open.pop() {
            let i = i as usize;
            let c = (i as i32 % self.w, i as i32 / self.w);
            if c == g {
                found = true;
                break;
            }
            let m = self.moves[i];
            for (k, (dx, dy)) in DIRS.iter().enumerate() {
                if m & (1 << k) == 0 {
                    continue;
                }
                let nb = (c.0 + dx, c.1 + dy);
                let step = if *dx != 0 && *dy != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
                let ni = self.idx(nb);
                let nc = cost[i] + step;
                if nc < cost[ni] {
                    cost[ni] = nc;
                    prev[ni] = i as u32;
                    open.push(Reverse((((nc + heur(nb)) * 1000.0) as u32, ni as u32)));
                }
            }
        }
        if !found {
            return Vec::new();
        }
        let mut squares = vec![g];
        let mut i = self.idx(g);
        while prev[i] != u32::MAX {
            i = prev[i] as usize;
            squares.push((i as i32 % self.w, i as i32 / self.w));
        }
        squares.reverse();
        // String-pull: keep only the corners you can't see past.
        let mut out = Vec::new();
        let mut anchor = 0;
        let mut k = 1;
        while k < squares.len() {
            if k + 1 < squares.len() && self.line_clear(squares[anchor], squares[k + 1]) {
                k += 1;
                continue;
            }
            out.push(self.center(squares[k].0, squares[k].1));
            anchor = k;
            k += 1;
        }
        out // the last corner is g itself
    }
}

#[cfg(test)]
mod tests {
    use crate::sim::{NewGame, Sim};

    #[test]
    fn paths_go_around_walls_not_through_them() {
        let content = std::sync::Arc::new(crate::content::ContentDb::builtin());
        let mut s = Sim::new(content.clone(), &NewGame::default());
        let n = super::nav(&mut s.world, &content);
        let r = s.world.rooms[0].clone();
        let (rw, rh) = r.def(&content).size;
        // From just north of a room to just inside its north wall, away from the doorway:
        // the walk has to go round through a door, not through the wall.
        let outside = (r.x as f32 + 1.0, r.y as f32 - 0.6);
        let inside = (r.x as f32 + 1.0, r.y as f32 + 0.6);
        let path = n.path(outside, inside);
        let mut len = 0.0;
        let mut at = outside;
        for p in &path {
            len += ((p.0 - at.0).powi(2) + (p.1 - at.1).powi(2)).sqrt();
            at = *p;
        }
        assert_eq!(*path.last().unwrap(), inside);
        assert!(len > 4.0, "walked {len} for a 1.2-cell gap through a wall: {path:?}");
        let _ = (rw, rh);
        // Every room's middle can be reached from the gate without crossing a wall.
        let gate = crate::agents::gate(&content);
        for room in &s.world.rooms {
            let (w, h) = room.def(&content).size;
            let mid = (room.x as f32 + w as f32 / 2.0, room.y as f32 + h as f32 / 2.0);
            let (a, b) = (n.nearest_free(gate), n.nearest_free(mid));
            assert!(!n.search(a, b).is_empty() || a == b, "no way into the {}", room.kind);
        }
    }
}
