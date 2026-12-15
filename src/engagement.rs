//! Fixed-step on-map engagements. Snapshot intent → simultaneous impacts →
//! casualties → movement and control. No draw call participates in adjudication.
use crate::{
    combat::{HP, headcount},
    field::*,
    game::*,
    movement::clear,
    terrain::*,
    world::*,
};
const REACH: i32 = 112;
const NEAR: i32 = 146;
const CONTACT: i32 = 176;
const CAP: i32 = 1000;
#[derive(Clone, Copy)]
enum Decision {
    Wait,
    Travel(Cell, Cell),
    Cast(Target, Coord, bool),
}

impl War {
    pub(crate) fn step_world(&mut self, g: &mut Game, map: &Terrain) {
        let t = self.step;
        self.effects.retain(|v| {
            t < v.at
                + match v.style {
                    Spark::Wreck => 95,
                    Spark::Down => 42,
                    _ => 10,
                }
        });
        self.drops.retain(|v| v.until > t);
        self.impacts(g);
        if self.defeated {
            return;
        }
        self.rival(g, map);
        let actions: Vec<_> = self.units.iter().map(|u| self.intent(g, map, u)).collect();
        for (i, action) in actions.into_iter().enumerate() {
            let u = &mut self.units[i];
            u.prev = u.pos;
            match action {
                Decision::Wait => {}
                Decision::Travel(goal, slot) => {
                    let tile = map.tile(grid(u.pos));
                    let mut speed = if u.kind == 2 { 6 } else { 5 };
                    if !tile.road {
                        speed -= 1;
                    }
                    if !u.red && (g.levels[9] >= 1 || g.owns(STATION)) {
                        speed += 1;
                    }
                    if u.captain == Some(3) {
                        speed += 1;
                    }
                    let pos = self.paths.walk(map, u.pos, goal, slot, speed);
                    if pos != u.pos {
                        u.face = (pos.0 - u.pos.0, pos.1 - u.pos.1);
                    }
                    u.pos = pos;
                }
                Decision::Cast(target, to, heal) => {
                    u.face = (to.0 - u.pos.0, to.1 - u.pos.1);
                    if u.next > t {
                        continue;
                    }
                    let jitter = 92 + roll(u.id as i32, t as i32, g.seed) % 17;
                    let mut power = [1380, 750, 0][u.kind] * jitter / 100;
                    if heal {
                        power = 580;
                    }
                    if !u.red {
                        let mut boost = 100 + g.levels[7] * 12 + 10 * u32::from(g.owns(PEAK));
                        if let Some(k) = u.captain {
                            boost += 15 * u32::from(k == 0) + 3 * (g.rank(k) - 1);
                        }
                        if self.buff_until > t && self.skill == 0 {
                            boost += 40;
                        }
                        power = power * boost / 100;
                    } else if g.hard {
                        power = power * 112 / 100;
                    }
                    if matches!(target, Target::Flag(_) | Target::Gate) && u.kind == 1 {
                        power *= 2;
                    }
                    u.fired = t;
                    let delay = if u.red && t < self.buff_until && self.skill == 3 {
                        6
                    } else {
                        0
                    };
                    u.next = t + if u.kind == 0 { 9 } else { 12 } + u64::from(u.id % 3) + delay;
                    self.shots.push(Shot {
                        from: u.pos,
                        to,
                        red: u.red,
                        target,
                        power,
                        at: t + 3,
                        heal,
                    });
                }
            }
        }
        self.space_ranks(map);
        self.posts_fire(g, map);
        self.work(g, map);
        self.checkpoints(g, map);
        self.recover_crates(g);
        if self.step.is_multiple_of(10) {
            let heal_all = self.buff_until > t && self.skill == 2;
            for u in &mut self.units {
                if !u.red && u.hp < HP[u.kind] && (heal_all || u.at_base() && !u.recent(t)) {
                    u.hp = (u.hp + if heal_all { 710 } else { 450 }).min(HP[u.kind]);
                }
            }
        }
    }

    fn intent(&self, g: &Game, map: &Terrain, u: &Unit) -> Decision {
        let t = self.step;
        let task = u.duty;
        let travel = |i: usize| Decision::Travel(map.spots[i], u.slot);
        let position = u.pos;
        let within = |to: Coord, r: i32| d2(position, to) <= r * r && clear(map, position, to);
        if task == Duty::Home {
            return travel(HOME);
        }
        if let Duty::Retreat(i) = task {
            return travel(i);
        }
        if let Duty::Move(c) = task {
            return Decision::Travel(c, u.slot);
        }
        if let Duty::Hunt(id) = task
            && let Some(target) = self.get(id)
        {
            if u.kind != 2 && within(target.pos, REACH) {
                return Decision::Cast(Target::Actor(id), target.pos, false);
            }
            // Use a stable waypoint for moving targets, and make the final
            // approach directly when both are on the same patch of dry land.
            if u.kind == 2 && within(target.pos, REACH) {
                return Decision::Wait;
            }
            let dest = grid(target.pos);
            return Decision::Travel(
                if d2(at(u.slot), target.pos) < 150 * 150 {
                    u.slot
                } else {
                    dest
                },
                dest,
            );
        }
        if u.kind == 1
            && u.next <= t
            && let Some(ally) = self
                .units
                .iter()
                .filter(|a| {
                    a.red == u.red && a.id != u.id && a.hp < HP[a.kind] * 4 / 5 && within(a.pos, 92)
                })
                .min_by_key(|a| (a.hp * 100 / HP[a.kind], a.id))
        {
            return Decision::Cast(Target::Actor(ally.id), ally.pos, true);
        }
        if u.kind != 2 {
            if task == Duty::Reserve
                && let Some(attacker) = self
                    .units
                    .iter()
                    .filter(|v| v.red && d2(v.pos, at(CAMP[0])) < 195 * 195)
                    .min_by_key(|v| (v.kind == 2, d2(v.pos, position), v.id))
            {
                if within(attacker.pos, REACH) {
                    return Decision::Cast(Target::Actor(attacker.id), attacker.pos, false);
                }
                let c = grid(attacker.pos);
                return Decision::Travel(c, c);
            }
            let grab = if matches!(
                task,
                Duty::Charge(_) | Duty::Take(_) | Duty::Assault | Duty::Raid(_)
            ) {
                NEAR
            } else {
                REACH
            };
            if let Some(enemy) = self
                .units
                .iter()
                .filter(|v| v.red != u.red && within(v.pos, grab))
                .min_by_key(|a| (a.kind == 2 && a.load == [0; 4], d2(a.pos, position), a.id))
            {
                if d2(enemy.pos, position) > REACH * REACH {
                    let c = grid(enemy.pos);
                    return Decision::Travel(c, c);
                }
                return Decision::Cast(Target::Actor(enemy.id), enemy.pos, false);
            }
            if matches!(task, Duty::Take(_) | Duty::Raid(_))
                && let Some(i) = task.site()
            {
                let target = at(map.spots[i]);
                if g.places[i].side != if u.red { Side::Red } else { Side::Blue }
                    && self.wall(g, i) > 0
                    && within(target, REACH)
                {
                    return Decision::Cast(Target::Flag(i), target, false);
                }
            }
            if matches!(task, Duty::Hold | Duty::Charge(_))
                && let Some(i) = (1..COUNT).find(|&i| {
                    g.places[i].side == Side::Red
                        && within(at(map.spots[i]), REACH)
                        && self.wall(g, i) > 0
                })
            {
                return Decision::Cast(Target::Flag(i), at(map.spots[i]), false);
            }
            if task == Duty::Assault && within(at(CAMP[0]), REACH) {
                return Decision::Cast(Target::Gate, at(CAMP[0]), false);
            }
        }
        match task {
            Duty::Reserve if d2(u.pos, at(u.slot)) > 10 * 10 => Decision::Travel(CAMP[0], u.slot),
            Duty::Charge(c) => Decision::Travel(c, u.slot),
            Duty::Take(i) | Duty::Raid(i) | Duty::Collect(i) => travel(i),
            Duty::Assault => travel(HOME),
            _ => Decision::Wait,
        }
    }
    fn space_ranks(&mut self, map: &Terrain) {
        // A short-range, symmetric correction keeps marching ranks readable.
        // A narrow crossing still permits the column to pass in single file.
        for i in 0..self.units.len() {
            let (before, tail) = self.units.split_at_mut(i);
            let a = &mut tail[0];
            for b in before {
                if a.red != b.red || (a.pos == a.prev && b.pos == b.prev) {
                    continue;
                }
                let r = if a.kind == 2 || b.kind == 2 { 23 } else { 17 };
                let sq = d2(a.pos, b.pos);
                if sq >= r * r {
                    continue;
                }
                let mut dx = a.pos.0 - b.pos.0;
                let mut dy = a.pos.1 - b.pos.1;
                if dx == 0 && dy == 0 {
                    dx = if a.id % 2 == 0 { 1 } else { -1 };
                    dy = if b.id % 2 == 0 { 1 } else { -1 };
                }
                let len = sq.isqrt().max(1);
                let amt = ((r - len + 1) / 2).clamp(1, 3);
                let offset = (dx * amt / len, dy * amt / len);
                for (u, sign) in [(&mut *a, 1), (&mut *b, -1)] {
                    if u.pos == u.prev || map.tile(grid(u.pos)).bridge {
                        continue;
                    }
                    let pt = (u.pos.0 + sign * offset.0, u.pos.1 + sign * offset.1);
                    let motion = (u.pos.0 - u.prev.0, u.pos.1 - u.prev.1);
                    let advance = (pt.0 - u.prev.0) * motion.0 + (pt.1 - u.prev.1) * motion.1;
                    if advance >= 4 && d2(u.prev, pt) <= 100 && clear(map, u.pos, pt) {
                        u.pos = pt;
                    }
                }
            }
        }
    }
    fn posts_fire(&mut self, g: &Game, map: &Terrain) {
        let t = self.step;
        for i in 0..COUNT {
            if i == HOME {
                if self.hq_next > t {
                    continue;
                }
            } else if self.posts[i].ready > t || self.wall(g, i) == 0 {
                continue;
            }
            let pos = at(map.spots[i]);
            let side = g.places[i].side;
            let radius = if i == HOME { CONTACT } else { NEAR };
            let Some(target) = self
                .units
                .iter()
                .filter(|u| {
                    let hostile = match side {
                        Side::Red => !u.red,
                        Side::Blue => u.red,
                        Side::Free => matches!(u.duty,Duty::Take(n)|Duty::Raid(n) if n==i),
                    };
                    hostile && d2(u.pos, pos) <= radius * radius && clear(map, pos, u.pos)
                })
                .min_by_key(|u| (d2(u.pos, pos), u.id))
            else {
                continue;
            };
            let damage = if i == HOME {
                self.hq_next = t + 9;
                1420 + g.levels[11] * 260
            } else {
                self.posts[i].ready = t + 10;
                (630 + Self::max_wall(g, i) / 57).min(5_200)
            };
            self.shots.push(Shot {
                from: pos,
                to: target.pos,
                red: !target.red,
                target: Target::Actor(target.id),
                power: damage,
                at: t + 3,
                heal: false,
            });
        }
    }

    fn impacts(&mut self, g: &mut Game) {
        let t = self.step;
        if !self.shots.iter().any(|s| s.at <= t) {
            return;
        }
        let mut delta = vec![(0u32, 0u32); self.units.len()];
        let mut hits = Vec::new();
        self.shots.retain(|s| {
            if s.at <= t {
                hits.push(*s);
                false
            } else {
                true
            }
        });
        for s in hits {
            match s.target {
                Target::Actor(id) => {
                    if let Ok(i) = self.units.binary_search_by_key(&id, |u| u.id) {
                        let u = &self.units[i];
                        if s.heal && u.red == s.red {
                            delta[i].1 += s.power;
                        }
                        if !s.heal && u.red != s.red {
                            delta[i].0 += if !u.red && self.buff_until > t && self.skill == 1 {
                                s.power * 60 / 100
                            } else {
                                s.power
                            };
                        }
                    }
                }
                Target::Flag(i) => {
                    let side = g.places[i].side;
                    if side == if s.red { Side::Red } else { Side::Blue } {
                        continue;
                    }
                    let hit = self.wall(g, i).min(s.power);
                    if hit > 0 {
                        self.posts[i].damage += hit;
                        self.posts[i].last_hit = t;
                        let fx = if self.wall(g, i) == 0 {
                            Spark::Breach
                        } else {
                            Spark::Hit
                        };
                        self.effect(s.to, fx, hit, !s.red);
                    }
                }
                Target::Gate => {
                    let damage = self.gate(g).min(s.power);
                    if damage == 0 {
                        continue;
                    }
                    self.hq_damage += damage;
                    if self.hq_hit == 0 || t > self.hq_hit + 60 {
                        self.last_alarm = t;
                        self.attack_since = t;
                        g.report(
                            Channel::Warning,
                            HOME,
                            "司令部遭袭",
                            "立刻召回增援，或消耗木材和钢材抢修港区。",
                        );
                    }
                    self.hq_hit = t;
                    self.effect(at(CAMP[0]), Spark::Hit, damage, false);
                    if self.gate(g) == 0 {
                        self.defeated = true;
                        self.stats.breaches += 1;
                        g.report(
                            Channel::Warning,
                            HOME,
                            "母港失守",
                            "战线暂时冻结，可重整防线后继续战役。",
                        );
                    }
                }
            }
        }
        let mut dead = Vec::new();
        for (i, (damage, heal)) in delta.into_iter().enumerate() {
            if damage == 0 && heal == 0 {
                continue;
            }
            let u = &mut self.units[i];
            let harm = damage.min(u.hp);
            u.hp -= harm;
            if harm > 0 {
                u.hit = t;
            }
            let repair = if u.hp == 0 {
                0
            } else {
                (HP[u.kind] - u.hp).min(heal)
            };
            u.hp += repair;
            let (pos, red) = (u.pos, u.red);
            if u.hp == 0 {
                dead.push(i);
            }
            if harm > 0 {
                self.focus = (self.focus + if red { 2 } else { 1 }).min(100);
                self.effect(pos, Spark::Hit, harm, red);
            }
            if repair > 0 {
                self.effect(pos, Spark::Heal, repair, red);
            }
        }
        let mut losses = [[0; 3]; 2];
        for i in dead.into_iter().rev() {
            let u = self.units.remove(i);
            let k = u.kind;
            losses[u.red as usize][k] += 1;
            if u.red {
                self.stats.killed[k] += 1;
                g.front.enemy_lost[k] += 1;
            } else {
                self.stats.lost[k] += 1;
                g.front.casualties[k] += 1;
                g.record.losses += 1;
                if u.at_base() {
                    g.stationed[k] -= 1;
                }
                if let Some(o) = u.captain
                    && !self.commander_busy(o)
                {
                    g.front.recovery[o] = g.time + 90;
                }
            }
            if u.load != [0; 4] {
                self.drop_cargo(u.pos, u.load);
            }
            self.effect(
                u.pos,
                if k == 2 { Spark::Wreck } else { Spark::Down },
                0,
                u.red,
            );
            if u.red
                && u.kind != 2
                && !self
                    .units
                    .iter()
                    .any(|v| v.red && v.batch == u.batch && v.kind != 2)
            {
                self.stats.repelled += 1;
                g.record.defended += 1;
                self.focus = (self.focus + 25).min(100);
                let site = u.duty.site().unwrap_or(HOME);
                g.report(
                    Channel::Battle,
                    site,
                    format!("第 {} 波敌军被击退", u.batch),
                    format!(
                        "本战区累计歼敌 {} 人、损毁敌车 {} 辆",
                        self.stats.killed[0] + self.stats.killed[1],
                        self.stats.killed[2]
                    ),
                );
            }
        }
        let [ours, _] = losses;
        if headcount(ours) > 0 {
            self.last_alarm = t;
            // Coalesce adjacent losses so lengthy clashes do not evict campaign mail.
            let detail = format!(
                "战区累计阵亡 {} 人，车辆损毁 {} 辆。伤亡已从现役兵力扣除。",
                self.stats.lost[0] + self.stats.lost[1],
                self.stats.lost[2]
            );
            if let Some(r) = g.reports.first_mut()
                && r.title == "战区 · 我军减员"
                && g.time - r.at <= 5
            {
                r.line = detail;
                r.at = g.time;
            } else {
                g.report(Channel::Warning, HOME, "战区 · 我军减员", detail);
            }
        }
    }
    fn drop_cargo(&mut self, pos: Coord, cargo: Cargo) {
        if self.drops.len() >= 80 {
            self.drops.remove(0);
        }
        self.drops.push(Crate {
            pos,
            cargo,
            until: self.step + 600,
        });
    }
    fn recover_crates(&mut self, g: &mut Game) {
        let mut cargo = [0; 4];
        self.drops.retain(|c| {
            if self
                .units
                .iter()
                .any(|u| !u.red && d2(u.pos, c.pos) < 40 * 40)
            {
                for (x, add) in cargo.iter_mut().zip(c.cargo) {
                    *x += add;
                }
                false
            } else {
                true
            }
        });
        if cargo != [0; 4] {
            let received = g.deposit(cargo).iter().sum::<u32>();
            self.stats.recovered += received;
            g.report(
                Channel::Success,
                HOME,
                "已收回散落补给",
                format!("回收入库 {received} 单位，超过仓储上限的部分无法保存。"),
            );
        }
    }
    fn work(&mut self, g: &mut Game, map: &Terrain) {
        let t = self.step;
        let mut delivered = [0; 4];
        let mut returned = [0; 3];
        let mut red_return = [0; 4];
        let mut pickups = 0;
        for i in (0..self.units.len()).rev() {
            let unit = &self.units[i];
            let pos = unit.pos;
            let slot = unit.slot;
            let reached = d2(at(slot), pos) < 8 * 8;
            match unit.duty {
                Duty::Move(_) | Duty::Charge(_) if reached => {
                    let u = &mut self.units[i];
                    if u.route.is_empty() {
                        u.reset(Duty::Hold, grid(pos));
                    } else {
                        let p = u.route.remove(0);
                        u.duty = p.duty();
                        u.slot = p.slot;
                    }
                }
                Duty::Hunt(target) if self.get(target).is_none() => {
                    self.units[i].reset(Duty::Hold, grid(pos))
                }
                Duty::Home if reached || d2(pos, at(CAMP[0])) < 115 * 115 => {
                    for (sum, n) in delivered.iter_mut().zip(unit.load) {
                        *sum += n;
                    }
                    let kind = unit.kind;
                    let officer = unit.captain;
                    let completed = unit.accomplished;
                    if unit.gathered && unit.cargo() > 0 {
                        pickups += 1;
                    }
                    let used = self
                        .units
                        .iter()
                        .filter(|u| u.at_base())
                        .map(|u| u.slot)
                        .collect::<Vec<_>>();
                    let seat = parade(g, kind, &used);
                    let u = &mut self.units[i];
                    u.captain = None;
                    u.gathered = false;
                    u.accomplished = false;
                    u.load = [0; 4];
                    u.slot = seat;
                    u.reset(Duty::Reserve, seat);
                    u.face = (1, 1);
                    g.stationed[kind] += 1;
                    returned[kind] += 1;
                    if let Some(o) = officer
                        && completed
                    {
                        g.experience[o] = (g.experience[o] + 1).min(27);
                        for partner in &mut self.units {
                            if partner.captain == Some(o) {
                                partner.accomplished = false;
                            }
                        }
                    }
                }
                Duty::Retreat(dest) => {
                    if g.places[dest].side != Side::Red {
                        if g.owns(FORT) {
                            self.units.remove(i);
                        } else {
                            self.red_withdraw(g, map, i);
                        }
                    } else if d2(pos, at(map.spots[dest])) < 72 * 72 {
                        for (sum, n) in red_return.iter_mut().zip(unit.load) {
                            *sum += n;
                        }
                        self.units.remove(i);
                    }
                }
                Duty::Take(_) | Duty::Assault
                    if unit.kind == 2
                        && unit.red
                        && !self
                            .units
                            .iter()
                            .any(|v| v.red && v.kind != 2 && v.batch == unit.batch) =>
                {
                    self.red_withdraw(g, map, i);
                }
                Duty::Assault if unit.kind == 2 && d2(pos, at(CAMP[0])) < 114 * 114 => {
                    if self.units.iter().any(|v| {
                        v.red
                            && v.kind != 2
                            && v.batch == unit.batch
                            && d2(v.pos, at(CAMP[0])) < 152 * 152
                    }) {
                        self.units[i].work += 1;
                        if self.units[i].work >= 30 {
                            self.steal(g, map, i);
                        }
                    }
                }
                Duty::Collect(site) if reached || d2(pos, at(map.spots[site])) < 92 * 92 => {
                    if g.places[site].side == Side::Red || self.posts[site].exhausted > t {
                        self.units[i].reset(Duty::Home, CAMP[0]);
                    } else {
                        let u = &mut self.units[i];
                        u.work += 1 + (u.kind == 1) as u32;
                        if u.work >= 80 {
                            let k = SITES[site].resource;
                            let n = u.capacity() * (100 + g.levels[8] * 20) / 100;
                            let before = u.cargo();
                            u.load[k] += n.saturating_sub(before);
                            u.gathered = before < n;
                            u.reset(Duty::Home, CAMP[0]);
                            self.effect(pos, Spark::Load, n, false);
                        }
                    }
                }
                _ => {}
            }
        }
        if pickups > 0 {
            g.record.gathered += 1;
            g.reward();
        }
        if red_return != [0; 4] {
            let n = red_return.iter().sum::<u32>();
            self.enemy_stock = (self.enemy_stock + n).min(460);
            self.stats.income += n;
        }
        if headcount(returned) > 0 {
            let actual = g.deposit(delivered).iter().sum::<u32>();
            g.record.delivered += actual;
            if actual > 0 {
                g.report(
                    Channel::Success,
                    HOME,
                    "野外部队 · 物资到港",
                    format!("已入库 {actual} 物资，累计运抵 {}", g.record.delivered),
                );
            }
        }
    }

    fn checkpoints(&mut self, g: &mut Game, map: &Terrain) {
        let t = self.step;
        let mut presence = [[0u32; 2]; COUNT];
        let mut claim = [[0u32; 2]; COUNT];
        let mut raid = [0u32; COUNT];
        for u in &self.units {
            if u.kind == 2 {
                continue;
            }
            let s = u.red as usize;
            for (i, c) in map.spots.iter().enumerate().skip(1) {
                if d2(u.pos, at(*c)) < NEAR * NEAR {
                    presence[i][s] += 1;
                }
            }
            if let Some(site) = u.duty.site()
                && site != HOME
                && d2(u.pos, at(map.spots[site])) < NEAR * NEAR
            {
                match u.duty {
                    Duty::Take(_) => claim[site][s] += 1,
                    Duty::Raid(_) => raid[site] += 1,
                    _ => {}
                }
            }
        }
        for i in 1..COUNT {
            let post = &mut self.posts[i];
            if t > post.last_hit + 220 && post.damage > 0 && claim[i] == [0, 0] && raid[i] == 0 {
                post.damage = post.damage.saturating_sub(115 + SITES[i].tier * 40);
            }
            if self.wall(g, i) > 0 {
                continue;
            }
            let [blue, red] = claim[i];
            let [friends, enemies] = presence[i];
            let post = &mut self.posts[i];
            if raid[i] > 0
                && enemies == 0
                && g.places[i].side == Side::Red
                && g.places[i].depleted_to <= g.time
            {
                post.raiding = (post.raiding + 14 + raid[i].min(12) * 3).min(CAP as u32);
                if post.raiding == CAP as u32 {
                    self.pillage(g, map, i);
                    continue;
                }
            } else {
                post.raiding = post.raiding.saturating_sub(10);
            }
            if blue > 0 && enemies == 0 && !g.owns(i) && (i != FORT || g.fort_open()) {
                post.capture = (post.capture + 12 + blue.min(9) as i32 * 3).min(CAP);
            } else if red > 0 && friends == 0 && g.places[i].side != Side::Red {
                post.capture = (post.capture - 12 - red.min(9) as i32 * 3).max(-CAP);
            } else {
                post.capture -= post.capture.signum() * post.capture.abs().min(6);
            }
            let side = post.capture.signum();
            if post.capture.abs() >= CAP {
                self.take_post(g, map, i, side < 0);
            }
        }
    }
    fn take_post(&mut self, g: &mut Game, map: &Terrain, i: usize, red: bool) {
        let pos = at(map.spots[i]);
        let site = &SITES[i];
        let belonged = g.owns(i);
        g.places[i] = Holding {
            side: if red { Side::Red } else { Side::Blue },
            guard: 0,
            depleted_to: 0,
            surveyed_to: 0,
        };
        self.posts[i] = Post {
            exhausted: self.posts[i].exhausted,
            ..Post::default()
        };
        g.front.reserves[i] = None;
        self.effect(pos, Spark::Secure, 0, red);
        if red {
            let mut goods = 0;
            self.posts[i].exhausted = self.step + 750;
            for k in 0..self.units.len() {
                if self.units[k].red && self.units[k].duty == Duty::Take(i) {
                    let u = &mut self.units[k];
                    let take = u.capacity().min(170u32.saturating_sub(goods));
                    u.load[site.resource] = take;
                    goods += take;
                    self.red_withdraw(g, map, k);
                }
            }
            self.last_alarm = self.step;
            g.report(
                Channel::Warning,
                i,
                format!(
                    "{} · {}",
                    site.name,
                    if belonged {
                        "我方失守"
                    } else {
                        "敌军占领"
                    }
                ),
                format!(
                    "敌军正在运走 {goods} {}。追击运输队可收回散落物资。",
                    GOODS[site.resource]
                ),
            );
        } else {
            for u in &mut self.units {
                if !u.red && matches!(u.duty,Duty::Take(n)|Duty::Raid(n) if n==i) {
                    u.accomplished = true;
                    if d2(pos, u.pos) <= NEAR * NEAR {
                        u.reset(Duty::Hold, grid(u.pos));
                    } else {
                        u.reset(Duty::Charge(map.spots[i]), u.slot);
                    }
                }
            }
            self.stats.flags += 1;
            g.record.captures += 1;
            self.focus = (self.focus + 20).min(100);
            g.report(
                Channel::Battle,
                i,
                format!("{} · 升起蓝旗", site.name),
                format!(
                    "开始持续产出 {}。部队留守，可框选后继续推进或回营。",
                    GOODS[site.resource]
                ),
            );
            if i == FORT {
                g.record.won_at = Some(g.time);
                g.threat = None;
                g.next_attack = 0;
                self.units.retain(|u| !u.red);
                self.shots.clear();
                self.next_wave = 0;
                g.report(
                    Channel::Success,
                    FORT,
                    "海湾归航",
                    "北境要塞被夺取，敌军停止出兵。",
                );
            }
        }
        g.reward();
    }
    fn pillage(&mut self, g: &mut Game, map: &Terrain, i: usize) {
        let k = SITES[i].resource;
        let mut amount = 0;
        let max = 300 + SITES[i].tier * 85;
        for u in self
            .units
            .iter_mut()
            .filter(|u| !u.red && u.duty == Duty::Raid(i))
        {
            if d2(u.pos, at(map.spots[i])) < NEAR * NEAR {
                let load = u.capacity()
                    * (100 + 20 * g.levels[8] + 30 * u32::from(u.captain == Some(1)))
                    / 100;
                let loot = load.saturating_sub(u.cargo()).min(max - amount);
                for n in &mut u.load {
                    *n += loot / 8;
                }
                u.load[k] += loot - 4 * (loot / 8);
                amount += loot;
                u.accomplished = true;
            }
            u.reset(Duty::Home, CAMP[0]);
        }
        self.posts[i].raiding = 0;
        g.places[i].depleted_to = g.time + 210;
        self.enemy_stock = self.enemy_stock.saturating_sub(amount / 3);
        self.stats.raids += 1;
        g.record.raids += 1;
        self.effect(at(map.spots[i]), Spark::Load, amount, false);
        g.report(
            Channel::Battle,
            i,
            format!("{} · 掠夺成功", SITES[i].name),
            format!("幸存者共装载 {amount} 单位物资，回营后入库。"),
        );
        g.reward();
    }
}
