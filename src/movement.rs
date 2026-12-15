//! Shared directions to a destination. One search serves the whole selection.
//! Only the resulting positions, never the transient route cache, enter a save.
use crate::{terrain::*, world::Point};
use std::{cmp::Reverse, collections::BinaryHeap, sync::Arc};

pub type Coord = (i32, i32);
pub fn at(c: Cell) -> Coord {
    (20 * c.0 + 10, 20 * c.1 + 10)
}
pub fn grid(p: Coord) -> Cell {
    (p.0.div_euclid(20), p.1.div_euclid(20))
}
pub fn point(p: Coord) -> Point {
    (p.0 as f32, p.1 as f32)
}
pub fn d2(a: Coord, b: Coord) -> i32 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}
fn from_index(i: usize) -> Cell {
    (i as i32 % COLS, i as i32 / COLS)
}
const NONE: u16 = u16::MAX;
const _: () = assert!(COLS * ROWS < NONE as i32);

#[derive(Debug, Default, Clone)]
pub(crate) struct Paths {
    fields: Vec<(Cell, Arc<[u16]>)>,
}
impl Paths {
    pub fn visit(&self, map: &Terrain, start: Coord, goal: Cell, mut push: impl FnMut(Coord)) {
        let end = at(goal);
        if d2(start, end) < 220 * 220 && clear(map, start, end) {
            push(end);
            return;
        }
        let Some((_, via)) = self.fields.iter().find(|(target, _)| *target == goal) else {
            if clear(map, start, end) {
                push(end);
            }
            return;
        };
        let mut here = grid(start);
        for _ in 0..(COLS + ROWS) * 2 {
            if here == goal {
                break;
            }
            let step = via[index(here)];
            if step == NONE {
                break;
            }
            here = from_index(step as usize);
            let pos = at(here);
            push(pos);
            if d2(pos, end) < 220 * 220 && clear(map, pos, end) {
                push(end);
                break;
            }
        }
    }
    pub fn next(&mut self, map: &Terrain, here: Cell, goal: Cell) -> Cell {
        if here == goal {
            return goal;
        }
        let idx = if let Some(i) = self.fields.iter().position(|(c, _)| *c == goal) {
            i
        } else {
            if self.fields.len() >= 12 {
                self.fields.remove(0);
            }
            self.fields.push((goal, flow(map, goal).into()));
            self.fields.len() - 1
        };
        let n = self.fields[idx].1[index(here)];
        if n == NONE {
            here
        } else {
            from_index(n as usize)
        }
    }
    pub fn walk(&mut self, map: &Terrain, pos: Coord, goal: Cell, slot: Cell, speed: i32) -> Coord {
        let here = grid(pos);
        let direct = at(slot);
        let to = if d2(pos, direct) <= 220 * 220 && clear(map, pos, direct) {
            direct
        } else {
            let dest = if d2(pos, at(goal)) < 64 * 64 {
                slot
            } else {
                goal
            };
            if here == dest {
                at(dest)
            } else {
                let next = self.next(map, here, dest);
                let next = at(next);
                if clear(map, pos, next) {
                    next
                } else {
                    at(here)
                }
            }
        };
        let new = toward(pos, to, speed);
        if clear(map, pos, new) {
            new
        } else {
            toward(pos, at(here), speed)
        }
    }
}
fn flow(map: &Terrain, goal: Cell) -> Vec<u16> {
    let mut via = vec![NONE; map.tiles.len()];
    let mut cost = vec![u32::MAX; via.len()];
    let mut open = BinaryHeap::new();
    let start = index(goal);
    cost[start] = 0;
    via[start] = start as u16;
    open.push(Reverse((0u32, start)));
    while let Some(Reverse((known, i))) = open.pop() {
        if known != cost[i] {
            continue;
        }
        let (x, y) = from_index(i);
        let tile = map.tiles[i];
        let rate = if tile.road {
            9
        } else {
            11 + (tile.forest * 3. + (tile.rock - 0.65).max(0.) * 16.) as u32
        };
        for (dx, dy) in [
            (0, -1),
            (1, 0),
            (-1, 0),
            (0, 1),
            (-1, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
        ] {
            let c = (x + dx, y + dy);
            if !map.reachable(c) {
                continue;
            }
            let diag = dx != 0 && dy != 0;
            if diag && (!map.reachable((x, c.1)) || !map.reachable((c.0, y))) {
                continue;
            }
            let next = known + if diag { rate * 14 / 10 } else { rate };
            let k = index(c);
            if next < cost[k] {
                cost[k] = next;
                via[k] = i as u16;
                open.push(Reverse((next, k)));
            }
        }
    }
    via
}
pub fn toward(p: Coord, to: Coord, speed: i32) -> Coord {
    let sq = d2(p, to);
    if sq <= speed * speed {
        return to;
    }
    let len = sq.isqrt();
    let axis = |v: i32| (v * speed + v.signum() * len / 2) / len;
    (p.0 + axis(to.0 - p.0), p.1 + axis(to.1 - p.1))
}
pub fn clear(map: &Terrain, a: Coord, b: Coord) -> bool {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let count = dx.abs().max(dy.abs()) / 6 + 1;
    let mut prev = grid(a);
    for i in 1..=count {
        let c = grid((a.0 + dx * i / count, a.1 + dy * i / count));
        if c == prev {
            continue;
        }
        if !map.reachable(c) || !map.reachable((prev.0, c.1)) || !map.reachable((c.0, prev.1)) {
            return false;
        }
        prev = c;
    }
    true
}

/// Stable grid slots. Avoid stacking at an order marker or assigning a tile in water.
pub fn formation(map: &Terrain, c: Cell, count: usize, ring: bool) -> Vec<Cell> {
    if count == 0 {
        return vec![];
    }
    let mut candidates = Vec::with_capacity(count + 64);
    for radius in 0..=24i32 {
        if ring && radius < 3 {
            continue;
        }
        for x in -radius..=radius {
            for y in -radius..=radius {
                if x.abs().max(y.abs()) != radius {
                    continue;
                }
                let destination = (c.0 + x, c.1 + y);
                if !map.reachable(destination) || !clear(map, at(c), at(destination)) {
                    continue;
                }
                if map
                    .spots
                    .iter()
                    .any(|s| d2(at(*s), at(destination)) < 35 * 35)
                {
                    continue;
                }
                candidates.push((x * x * 3 + y * y * 5, destination));
            }
        }
        if candidates.len() >= count && radius >= 3 {
            break;
        }
    }
    candidates.sort_unstable();
    let mut slots: Vec<_> = candidates.into_iter().take(count).map(|v| v.1).collect();
    slots.resize(count, c);
    slots
}
