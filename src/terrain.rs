//! Seeded terrain. All positions and all routes live in world space, never in window coordinates.
use crate::world::*;
use std::{cmp::Reverse, collections::BinaryHeap};
pub const COLS: i32 = 240;
pub const ROWS: i32 = 160;
pub const CELL: f32 = 20.;
pub const WIDTH: f32 = COLS as f32 * CELL;
pub const HEIGHT: f32 = ROWS as f32 * CELL;
pub type Cell = (i32, i32);
pub const CAMP: [Cell; 7] = [
    (51, 88),
    (57, 82),
    (45, 82),
    (59, 88),
    (57, 94),
    (46, 94),
    (43, 88),
];
pub const DEFAULT_VIEW: Point = (1000., 1740.);
pub const CROSSINGS: [i32; 3] = [35, 81, 122];

const ANCHORS: [Cell; COUNT] = [
    CAMP[0],
    (34, 79),
    (66, 89),
    (65, 75),
    (187, 57),
    (199, 128),
    (106, 81),
    (31, 54),
    (205, 25),
    (164, 127),
    (153, 63),
    (39, 104),
    (51, 70),
    (86, 63),
    (63, 44),
    (65, 21),
    (89, 93),
    (73, 111),
    (41, 129),
    (76, 134),
    (107, 113),
    (117, 133),
    (103, 36),
    (145, 34),
    (149, 87),
    (170, 105),
    (163, 17),
    (205, 83),
    (219, 52),
    (185, 82),
    (211, 108),
    (31, 27),
];
pub fn center(c: Cell) -> Point {
    ((c.0 as f32 + 0.5) * CELL, (c.1 as f32 + 0.5) * CELL)
}
pub fn cell(p: Point) -> Cell {
    ((p.0 / CELL).floor() as i32, (p.1 / CELL).floor() as i32)
}
pub fn index(c: Cell) -> usize {
    (c.1 * COLS + c.0) as usize
}
pub fn inside(c: Cell) -> bool {
    (0..COLS).contains(&c.0) && (0..ROWS).contains(&c.1)
}
fn position(i: usize) -> Cell {
    (i as i32 % COLS, i as i32 / COLS)
}
pub fn roll(x: i32, y: i32, seed: u32) -> u32 {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x632b_e5ab) ^ seed;
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846c_a68b);
    v ^ (v >> 16)
}
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let a = x.floor() as i32;
    let b = y.floor() as i32;
    let smooth = |t: f32| t * t * (3. - 2. * t);
    let u = smooth(x - a as f32);
    let v = smooth(y - b as f32);
    let n = |dx, dy| roll(a + dx, b + dy, seed) as f32 / u32::MAX as f32;
    (n(0, 0) * (1. - u) + n(1, 0) * u) * (1. - v) + (n(0, 1) * (1. - u) + n(1, 1) * u) * v
}

#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub altitude: f32,
    pub forest: f32,
    pub rock: f32,
    pub road: bool,
    pub bridge: bool,
}
impl Tile {
    pub fn passable(self) -> bool {
        self.altitude > 0. || self.bridge
    }
}
#[derive(Debug)]
pub struct Route {
    pub nodes: Vec<Point>,
    cumulative: Vec<f32>,
}
impl Route {
    pub(crate) fn new(nodes: Vec<Point>) -> Self {
        let mut cumulative = vec![0.];
        for pair in nodes.windows(2) {
            cumulative.push(cumulative.last().unwrap() + distance(pair[0], pair[1]));
        }
        Self { nodes, cumulative }
    }
    pub fn length(&self) -> f32 {
        *self.cumulative.last().unwrap()
    }
    pub fn at(&self) -> Point {
        *self.nodes.last().unwrap()
    }
    pub fn along(&self, rel: f32) -> Point {
        let d = rel.clamp(0., 1.) * self.length();
        let i = self.cumulative.partition_point(|&n| n < d);
        if i == 0 {
            return self.nodes[0];
        }
        let (x, y) = self.nodes[i - 1];
        let end = self.nodes[i];
        let t = (d - self.cumulative[i - 1]) / (self.cumulative[i] - self.cumulative[i - 1]);
        (x + (end.0 - x) * t, y + (end.1 - y) * t)
    }
}
#[derive(Debug)]
pub struct Terrain {
    pub seed: u32,
    pub tiles: Vec<Tile>,
    pub routes: [Route; COUNT],
    pub spots: [Cell; COUNT],
    pub bridges: [Cell; 3],
    reachable: Vec<bool>,
}
fn river(y: f32, seed: u32) -> f32 {
    let t = seed as f32 % 31.;
    125. + (y * 0.087 + t).sin() * 7. + (y * 0.171 + 0.7 * t).cos() * 3. + (y * 0.35).sin()
}
fn terrain_at(c: Cell, seed: u32) -> Tile {
    let (x, y) = (c.0 as f32, c.1 as f32);
    let n = |scale: f32, offset| noise(x / scale, y / scale, seed ^ offset);
    let det = (n(9., 7) - 0.5) * 4.6 + (n(3., 5) - 0.5) * 1.8;
    let coast = (x - 15. - (y * 0.071).sin() * 4.)
        .min(226. - x + (y * 0.11).cos() * 4.)
        .min(y - 8.)
        .min(148. - y + (x * 0.069).sin() * 4.)
        + (n(25., 9) - 0.5) * 9.
        + det;
    let inlet = |a: f32, b: f32, w: f32, h: f32| ((x - a).hypot((y - b) * w / h) - w) + det;
    let mut elevation = coast
        .min(inlet(16., 97., 21., 14.))
        .min(inlet(199., 151., 24., 20.))
        .min(inlet(149., 146., 16., 20.))
        .min(inlet(83., 46., 7., 4.))
        .min(inlet(190., 99., 8., 5.))
        .min(inlet(49., 45., 6., 9.));
    let river_d = (x - river(y, seed)).abs() - (2.6 + 1.65 * n(11., 8) + 0.45 * det);
    elevation = elevation.min(river_d);
    let bridge = CROSSINGS.contains(&c.1) && river_d <= 0.;
    let mut rock = n(13., 601) * 0.63 + n(6., 338) * 0.37;
    if y < 22. {
        rock += 0.16;
    }
    let mut forest = n(9., 15) * 0.72 + n(4., 64) * 0.28;
    if (x - 51.).abs() < 12. && (y - 88.).abs() < 10. {
        elevation = elevation.max(2.);
        forest = forest.min(0.45);
        rock = rock.min(0.42);
    }
    Tile {
        altitude: elevation,
        forest,
        rock,
        road: false,
        bridge,
    }
}
impl Terrain {
    pub fn generate(seed: u32) -> Self {
        let mut tiles = (0..(COLS * ROWS) as usize)
            .map(|i| terrain_at(position(i), seed))
            .collect::<Vec<_>>();
        let bridges = CROSSINGS.map(|y| (river(y as f32, seed).round() as i32, y));
        // Only candidates in the home component may become destinations.
        let mut reached = vec![false; tiles.len()];
        let mut stack = vec![CAMP[0]];
        reached[index(CAMP[0])] = true;
        while let Some((x, y)) = stack.pop() {
            for c in [(x + 1, y), (x - 1, y), (x, y - 1), (x, y + 1)] {
                if inside(c) && !reached[index(c)] && tiles[index(c)].passable() {
                    reached[index(c)] = true;
                    stack.push(c);
                }
            }
        }
        let mut spots = ANCHORS;
        for i in 1..COUNT {
            let mut target = ANCHORS[i];
            let radius = match i {
                1 | 2 | 5 | 6 => 1,
                3 | 11 | 12 => 2,
                _ => 5,
            };
            let span = 2 * radius + 1;
            target.0 += (roll(i as i32, 1, seed) % span) as i32 - radius as i32;
            target.1 += (roll(i as i32, 2, seed) % span) as i32 - radius as i32;
            let mut best = (i32::MAX, target);
            for v in -18..=18 {
                for u in -18..=18 {
                    let c = (target.0 + u, target.1 + v);
                    if !inside(c) || !reached[index(c)] || tiles[index(c)].altitude < 2.2 {
                        continue;
                    }
                    if spots[..i]
                        .iter()
                        .any(|&(a, b)| (a - c.0).abs() < 10 && (b - c.1).abs() < 9)
                    {
                        continue;
                    }
                    if CAMP
                        .iter()
                        .any(|&(a, b)| (a - c.0).abs() < 7 && (b - c.1).abs() < 7)
                    {
                        continue;
                    }
                    let coastal = matches!(i, 5 | 11);
                    let score = (u * u + v * v) * 10
                        + if coastal {
                            ((tiles[index(c)].altitude - 2.5).abs() * 35.) as i32
                        } else {
                            0
                        };
                    if score < best.0 {
                        best = (score, c);
                    }
                }
            }
            spots[i] = if best.0 < i32::MAX {
                best.1
            } else {
                reached
                    .iter()
                    .enumerate()
                    .filter(|(k, ok)| {
                        **ok && tiles[*k].altitude >= 2. && !spots[..i].contains(&position(*k))
                    })
                    .min_by_key(|(k, _)| distance(center(target), center(position(*k))) as u32)
                    .map(|(k, _)| position(k))
                    .unwrap_or(CAMP[0])
            };
        }
        // Grow an inexpensive spanning road network. Subsequent searches favor previously
        // built segments but will take a short bypass instead of making a very long detour.
        let mut order: Vec<usize> = (1..COUNT).collect();
        order.sort_by_key(|&i| distance(center(spots[0]), center(spots[i])) as i32);
        let mut routes = std::array::from_fn(|_| Route::new(vec![center(spots[0])]));
        for i in order {
            let path = find_path(&tiles, spots[0], spots[i]);
            for &pos in &path {
                tiles[index(pos)].road = true;
            }
            routes[i] = Route::new(path.into_iter().map(center).collect());
        }
        Self {
            seed,
            tiles,
            routes,
            spots,
            bridges,
            reachable: reached,
        }
    }
    pub fn between(&self, from: usize, to: usize) -> Route {
        Route::new(
            find_path(&self.tiles, self.spots[from], self.spots[to])
                .into_iter()
                .map(center)
                .collect(),
        )
    }
    pub fn reachable(&self, c: Cell) -> bool {
        inside(c) && self.reachable[index(c)]
    }
    pub fn landing(&self, c: Cell) -> Option<Cell> {
        if !inside(c) {
            return None;
        }
        if self.reachable(c) {
            return Some(c);
        }
        (-6i32..=6)
            .flat_map(|dy| (-6i32..=6).map(move |dx| (dx, dy)))
            .filter(|&(dx, dy)| self.reachable((c.0 + dx, c.1 + dy)))
            .min_by_key(|&(dx, dy)| dx * dx + dy * dy)
            .map(|(dx, dy)| (c.0 + dx, c.1 + dy))
    }
    pub fn tile(&self, c: Cell) -> Tile {
        self.tiles[index(c)]
    }
    pub fn place_ok(&self, c: Cell, camp: &[Cell; 7], moving: usize) -> bool {
        if !inside(c) || distance(center(c), center(CAMP[0])) > CELL * 12.5 {
            return false;
        }
        if self.tile(c).altitude < 1.6 || self.tile(c).rock > 0.72 || self.tile(c).bridge {
            return false;
        }
        !camp
            .iter()
            .enumerate()
            .any(|(i, &b)| i != moving && (c.0 - b.0).abs() < 5 && (c.1 - b.1).abs() < 5)
            && self.spots[1..]
                .iter()
                .all(|b| (c.0 - b.0).abs() >= 6 || (c.1 - b.1).abs() >= 6)
    }
}
// A* on eight neighbors. Diagonal shortcuts may not pass through a water corner.
fn find_path(tiles: &[Tile], from: Cell, to: Cell) -> Vec<Cell> {
    let start = index(from);
    let goal = index(to);
    let mut dist = vec![u32::MAX; tiles.len()];
    let mut via = vec![usize::MAX; tiles.len()];
    let mut heap = BinaryHeap::new();
    dist[start] = 0;
    heap.push(Reverse((0, 0, start)));
    while let Some(Reverse((_, cost, i))) = heap.pop() {
        if i == goal {
            break;
        }
        if cost != dist[i] {
            continue;
        }
        let (x, y) = position(i);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let c = (x + dx, y + dy);
                if !inside(c) || (dx == 0 && dy == 0) {
                    continue;
                }
                let k = index(c);
                let tile = tiles[k];
                if !tile.passable() {
                    continue;
                }
                let diagonal = dx != 0 && dy != 0;
                if diagonal
                    && (!tiles[index((c.0, y))].passable() || !tiles[index((x, c.1))].passable())
                {
                    continue;
                }
                let rate = if tile.road {
                    8
                } else {
                    13 + (tile.forest * 5. + (tile.rock - 0.56).max(0.) * 51.) as u32
                };
                let step = if diagonal { rate * 14 / 10 } else { rate };
                let total = cost + step;
                if total >= dist[k] {
                    continue;
                }
                dist[k] = total;
                via[k] = i;
                let (a, b) = (c.0.abs_diff(to.0), c.1.abs_diff(to.1));
                let estimate = 8 * a.max(b) + 3 * a.min(b);
                heap.push(Reverse((total + estimate, total, k)));
            }
        }
    }
    let mut path = vec![to];
    let mut cur = goal;
    while cur != start {
        cur = via[cur];
        assert_ne!(cur, usize::MAX, "isolated destination {to:?}");
        path.push(position(cur));
    }
    path.reverse();
    path
}
