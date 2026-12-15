//! The red faction pays from a separate warehouse, travels over the same tiles
//! and must deliver its cargo to a surviving red depot before it can spend it.
use crate::{field::*, game::*, terrain::*, world::*};

impl War {
    pub(crate) fn rival(&mut self, g: &mut Game, map: &Terrain) {
        if g.owns(FORT) {
            self.next_wave = 0;
            return;
        }
        if self.step.is_multiple_of(2 * HZ) {
            let holdings = g.places.iter().filter(|p| p.side == Side::Red).count() as u32;
            self.enemy_stock = (self.enemy_stock + 1 + holdings / 15 + u32::from(g.hard)).min(460);
        }
        if self.step < self.next_wave {
            return;
        }
        let raid = self.wave % 3 != 1 && self.wave % 5 != 4;
        let announced = self.wave == 0 && self.next_wave == 30;
        let eligible = |i: usize| {
            g.places[i].side != Side::Red
                && g.live_at(i).is_none()
                && !self.units.iter().any(|u| u.red && u.duty == Duty::Take(i))
                && !g
                    .marches
                    .iter()
                    .any(|m| m.plan.dest == i && m.plan.order.battle())
        };
        let target = if announced && eligible(self.objective) {
            self.objective
        } else if !raid {
            HOME
        } else {
            (1..COUNT)
                .filter(|&i| eligible(i))
                .min_by_key(|&i| {
                    let c = map.spots[i];
                    let distance = d2(at(c), at(CAMP[0])).isqrt();
                    let borders = if g.owns(i) { -325 } else { 0 };
                    let work = if g.marches.iter().any(|m| m.plan.dest == i) {
                        -220
                    } else {
                        0
                    };
                    let stock = if self.posts[i].exhausted > self.step {
                        290
                    } else {
                        0
                    };
                    let bonus = SITES[i].rate.iter().sum::<u32>() as i32;
                    let preference = if self.wave == 0 && i == MILL { -400 } else { 0 };
                    distance + borders + work + stock - bonus * 3
                        + preference
                        + (roll(i as i32, self.wave as i32, g.seed) % 65) as i32
                })
                .unwrap_or(HOME)
        };
        let source = if announced && g.places[self.launch].side == Side::Red {
            self.launch
        } else {
            nearest_red(g, map, at(map.spots[target]))
        };
        let assault = target == HOME;
        let desired = if assault {
            11
        } else if g.owns(target) {
            10
        } else {
            7
        };
        let extra = (self.wave / 2).min(12) as usize + if g.hard { 3 } else { 0 };
        let disruption = if g.places[source].depleted_to > g.time {
            3
        } else {
            0
        };
        let n = (desired + extra - disruption)
            .min(MAX_RED.saturating_sub(self.red_count()))
            .min(self.enemy_stock as usize / 7);
        if n < 4 {
            self.next_wave = self.step + 90;
            return;
        }
        self.enemy_stock -= n as u32 * 7;
        self.wave += 1;
        self.objective = target;
        self.launch = source;
        self.next_wave = self.step
            + if self.wave == 1 {
                if g.hard { 255 } else { 340 }
            } else if g.hard {
                390
            } else {
                530
            };
        g.wave += 1;
        let duty = if assault {
            Duty::Assault
        } else {
            Duty::Take(target)
        };
        let start = crate::movement::formation(map, map.spots[source], n, true);
        let dest = crate::movement::formation(map, map.spots[target], n, true);
        for (i, (&spawn, &slot)) in start.iter().zip(&dest).enumerate() {
            let kind = if i == n - 1 {
                2
            } else if i % 6 == 4 {
                1
            } else {
                0
            };
            self.spawn(kind, spawn, true, source, duty, slot);
        }
        self.last_alarm = self.step;
        g.report(
            Channel::Warning,
            target,
            if assault {
                "敌袭 · 目标铁湾港".into()
            } else {
                format!("敌军出营 · 争夺{}", SITES[target].name)
            },
            format!(
                "第 {} 波 · {} 个单位从{}出发，可在途中拦截。",
                self.wave, n, SITES[source].name
            ),
        );
    }
    pub(crate) fn red_withdraw(&mut self, g: &Game, map: &Terrain, index: usize) {
        let u = &mut self.units[index];
        let dest = if g.places[u.origin].side == Side::Red {
            u.origin
        } else {
            nearest_red(g, map, u.pos)
        };
        u.reset(Duty::Retreat(dest), map.spots[dest]);
    }
    pub(crate) fn steal(&mut self, g: &mut Game, map: &Terrain, index: usize) {
        let loss = std::array::from_fn(|i| g.stores[i].min(if i == 3 { 14 } else { 27 }));
        if loss == [0; 4] {
            return;
        }
        for (n, taken) in g.stores.iter_mut().zip(loss) {
            *n -= taken;
        }
        let u = &mut self.units[index];
        u.load = loss;
        self.stats.taken += u.cargo();
        let pos = u.pos;
        self.red_withdraw(g, map, index);
        self.effect(pos, Spark::Load, loss.iter().sum(), true);
        g.report(
            Channel::Warning,
            HOME,
            "敌车正在撤离",
            format!(
                "仓库被劫走 {} 物资。拦下红方运输车，靠近货箱可收回。",
                loss.iter().sum::<u32>()
            ),
        );
    }
}
pub(crate) fn nearest_red(g: &Game, map: &Terrain, pos: Coord) -> usize {
    (1..COUNT)
        .filter(|&i| g.places[i].side == Side::Red)
        .min_by_key(|&i| d2(at(map.spots[i]), pos))
        .unwrap_or(FORT)
}
