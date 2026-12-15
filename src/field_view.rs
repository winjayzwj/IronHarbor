//! Projection-only view of the persistent land simulation.
use crate::{
    board::brackets,
    command::Control,
    draw::*,
    ui::{Action::*, Harbor},
};
use Button::*;
use Face::*;
use iron_harbor::{combat::HP, field::*, game::*, terrain::*, world::*};

pub const BLUE: u32 = 0x6fe7ff;
pub const GREEN: u32 = 0x69f79b;
pub const CORAL: u32 = 0xff684a;
fn hue(red: bool) -> u32 {
    if red { CORAL } else { BLUE }
}
fn sprite(p: &mut Pen, i: usize, x: f32, y: f32, w: f32) {
    p.image(rect(x - w * 0.5, y - w * 0.5, w, w), &p.art.field_fx[i]);
}
fn ring(p: &mut Pen, x: f32, y: f32, w: f32, h: f32, color: u32) {
    for (dx, dy, len) in [
        (-0.32, -0.5, 0.64),
        (-0.32, 0.5, 0.64),
        (-0.45, -0.31, 0.14),
        (0.31, -0.31, 0.14),
        (-0.45, 0.31, 0.14),
        (0.31, 0.31, 0.14),
    ] {
        p.fill(rect(x + w * dx, y + h * dy, w * len, 1.55), color);
    }
    for d in [-1., 1.] {
        p.fill(
            rect(x + d * w * 0.47 - 0.9, y - h * 0.23, 1.7, h * 0.58),
            color,
        );
    }
}
fn dots(p: &mut Pen, start: Point, end: Point, phase: f32, color: u32) {
    let len = distance(start, end);
    if len < 5. {
        return;
    }
    let n = (len / 13.).ceil().min(170.) as usize;
    for i in 0..n {
        let f = (i as f32 + phase) / n as f32;
        let x = start.0 + (end.0 - start.0) * f;
        let y = start.1 + (end.1 - start.1) * f;
        if p.layout.map.has((x, y)) {
            p.wash(rect(x - 2., y - 2., 4.5, 4.5), INK, 149);
            p.fill(rect(x - 1., y - 1., 2.6, 2.6), color);
        }
    }
}
impl Harbor {
    pub fn radar_units(&self, p: &mut Pen, r: Rect) {
        let w = self.war();
        let project = |(x, y): Point| (r.x + x * r.w / WIDTH, r.y + y * r.h / HEIGHT);
        for c in &w.drops {
            let (x, y) = project(point(c.pos));
            p.fill(rect(x - 1., y - 1., 3., 3.), GOLD);
        }
        for u in &w.units {
            let (x, y) = project(u.loc(self.field_blend()));
            let c = if self.orders.chosen(u.id) {
                GREEN
            } else {
                hue(u.red)
            };
            if u.recent(w.step) {
                p.wash(rect(x - 4., y - 4., 9., 9.), 0xff8d38, 128);
            }
            p.fill(rect(x - 1., y - 1., 3., 3.), c);
        }
    }
    pub fn draw_field(&self, p: &mut Pen) {
        let w = self.war();
        let scene = self.layout.map;
        let scale = self.cam.unit(self.layout);
        let time = w.step as f32 + self.field_blend();
        let phase = if self.book.reduced {
            0.
        } else {
            (time * 0.091).fract()
        };
        self.draw_control_points(p, scale);
        self.draw_orders(p, phase);
        for drop in &w.drops {
            let (x, y) = self.project(point(drop.pos));
            if !scene.inset(-45.).has((x, y)) {
                continue;
            }
            let width = 33. * scale;
            if self.cam.overview {
                p.fill(rect(x - 2., y - 2., 4., 4.), GOLD);
                continue;
            }
            ring(p, x, y, width, width * 0.33, GOLD);
            sprite(p, 10, x, y - width * 0.41, width);
            p.wash(rect(x - 20., y - width - 14., 40., 15.), INK, 194);
            p.center(
                &format!("+{}", drop.cargo.iter().sum::<u32>()),
                rect(x - 20., y - width - 14., 40., 15.),
                11.,
                GOLD,
                Strong,
            );
        }
        if !self.cam.overview {
            for fx in &w.effects {
                let (x, y) = self.project(point(fx.pos));
                if !scene.inset(-60.).has((x, y)) {
                    continue;
                }
                if fx.style == Spark::Wreck {
                    sprite(p, 11, x, y - 13. * scale, 41. * scale);
                }
                if fx.style == Spark::Down {
                    let c = if fx.red { 0xb65749 } else { 0x31809b };
                    p.wash(
                        rect(x - 9. * scale, y - 3. * scale, 18. * scale, 5. * scale),
                        INK,
                        121,
                    );
                    p.wash(
                        rect(x - 6. * scale, y - 7. * scale, 12. * scale, 6. * scale),
                        c,
                        179,
                    );
                    p.wash(
                        rect(x - 3. * scale, y - 10. * scale, 6. * scale, 4. * scale),
                        c,
                        183,
                    );
                    p.fill(rect(x - 1., y - 18. * scale, 2., 11. * scale), TEXT);
                    p.fill(rect(x - 4. * scale, y - 15. * scale, 8. * scale, 2.), TEXT);
                }
            }
        }
        let mut index = w
            .units
            .iter()
            .filter(|u| scene.inset(-50. * scale).has(self.actor_center(u)))
            .collect::<Vec<_>>();
        index.sort_unstable_by_key(|u| (u.pos.1, u.id));
        for u in index {
            let chosen = self.orders.chosen(u.id);
            let (x, y) = self.project(u.loc(self.field_blend()));
            if self.cam.overview || self.cam.zoom < 0.49 {
                let c = if chosen { GREEN } else { hue(u.red) };
                if scene.has((x, y)) {
                    p.frame(rect(x - 3., y - 3., 7., 7.), c, INK, 1.);
                    p.hit(rect(x - 4., y - 4., 9., 9.), Direct(Control::Actor(u.id)));
                }
                continue;
            }
            self.actor(p, u, (x, y), time, chosen);
        }
        if !self.cam.overview {
            self.impacts(p, time, scale);
        }
        if let Some((pt, instant, red)) = self.orders.ping {
            let a = instant.elapsed().as_secs_f32() / 0.78;
            if a < 1. {
                let (x, y) = self.project(pt);
                let size = 22. + 40. * (1. - a) * (1. - a);
                let color = if red { CORAL } else { GREEN };
                ring(p, x, y, size, size * 0.57, color);
                brackets(p, rect(x - 8., y - 6., 16., 12.), color, 4.);
            }
        }
        if self.tab == crate::ui::Tab::Map
            && !self.orders.dragging()
            && !self.orders.pick.is_empty()
            && scene.has(self.cursor)
        {
            self.preview_order(p);
        }
        if let Some(r) = self.orders.marquee(self.cursor) {
            p.wash(r, 0x479cdf, 46);
            for b in [
                rect(r.x, r.y, r.w, 1.4),
                rect(r.x, r.y + r.h, r.w, 1.4),
                rect(r.x, r.y, 1.4, r.h),
                rect(r.x + r.w, r.y, 1.4, r.h),
            ] {
                p.fill(b, 0xb0ecff);
            }
            brackets(p, r, 0xf1ffff, 7.);
            let n = w
                .units
                .iter()
                .filter(|u| !u.red && r.has(self.actor_center(u)))
                .count();
            let label = rect(self.cursor.0 + 9., self.cursor.1 + 9., 78., 24.);
            p.frame(label, INK, SKY, 3.);
            p.center(&format!("框选  {n}"), label, 13., SKY, Strong);
        }
    }
    fn preview_order(&self, p: &mut Pen) {
        let hit = self.hover;
        if !matches!(
            hit,
            None | Some(Select(_) | Building(_) | Direct(Control::Actor(_)))
        ) {
            return;
        }
        let world = self.cam.world(self.layout, self.cursor);
        let (x, y) = self.cursor;
        let Ok(task) = self.orders.order_at(self.game(), world, hit) else {
            return;
        };
        let mut color = match task {
            Duty::Take(_) | Duty::Hunt(_) | Duty::Raid(_) => RED,
            Duty::Collect(_) => GOLD,
            _ => GREEN,
        };
        let note = match task {
            Duty::Move(c) | Duty::Charge(c) => {
                if self.game().terrain().landing(c).is_none() {
                    color = RED;
                    "深水区".to_string()
                } else if self.orders.aim.is_some() {
                    task.name().to_string()
                } else {
                    String::new()
                }
            }
            Duty::Hunt(_) => "追击".to_string(),
            _ => task.name().to_string(),
        };
        let radius = if self.cam.overview { 9. } else { 13. };
        brackets(
            p,
            rect(x - radius, y - radius, radius * 2., radius * 2.),
            color,
            5.,
        );
        if !note.is_empty() {
            let tx = if x + 80. > self.layout.map.w {
                x - 78.
            } else {
                x + 16.
            };
            let tag = rect(tx, y + 11., 61., 23.);
            p.frame(tag, DARK, color, 2.);
            p.center(&note, tag, 12., color, Strong);
        }
    }
    fn draw_orders(&self, p: &mut Pen, phase: f32) {
        let w = self.war();
        let mut keys = Vec::with_capacity(8);
        for u in &w.units {
            let picked = self.orders.chosen(u.id);
            if !picked && !u.red {
                continue;
            }
            if u.red && !self.labels {
                continue;
            }
            let Some(target) = w.waypoint(self.game(), u) else {
                continue;
            };
            let goal = match u.duty {
                Duty::Move(c) | Duty::Charge(c) => at(c),
                _ => target,
            };
            let key = (u.red, u.duty);
            if !keys.contains(&key) && keys.len() < 12 {
                keys.push(key);
                let a = self.project(u.loc(self.field_blend()));
                let b = self.project(point(goal));
                let color = if u.red { CORAL } else { GREEN };
                if !u.recent(w.step) || distance(a, b) > 140. {
                    let mut prev = a;
                    let mut offset = phase * 14.;
                    w.trace(self.game(), u.pos, grid(goal), |at| {
                        let here = self.project(point(at));
                        let span = distance(prev, here);
                        if span > 0.01 {
                            while offset < span {
                                let t = offset / span;
                                let x = prev.0 + (here.0 - prev.0) * t;
                                let y = prev.1 + (here.1 - prev.1) * t;
                                if p.layout.map.has((x, y)) {
                                    p.wash(rect(x - 2., y - 2., 4.5, 4.5), INK, 165);
                                    p.fill(rect(x - 1., y - 1., 2.6, 2.6), color);
                                }
                                offset += 14.;
                            }
                            offset -= span;
                        }
                        prev = here;
                    });
                }
                if picked && self.layout.map.has(b) {
                    brackets(p, rect(b.0 - 9., b.1 - 7., 18., 14.), color, 6.);
                }
                if picked {
                    let mut from = b;
                    for (j, pt) in u.route.iter().enumerate() {
                        let pos = self.project(center(pt.goal));
                        dots(p, from, pos, phase, SKY);
                        if self.layout.map.has(pos) {
                            let area = rect(pos.0 - 10., pos.1 - 11., 20., 22.);
                            p.frame(area, DARK, SKY, 4.);
                            p.center(&(j + 2).to_string(), area, 12., SKY, Mono);
                        }
                        from = pos;
                    }
                }
            }
            if picked && !self.cam.overview && matches!(u.duty, Duty::Move(_) | Duty::Charge(_)) {
                let (x, y) = self.project(center(u.slot));
                p.wash(rect(x - 3., y - 2., 7., 4.), GREEN, 181);
            }
        }
    }
    fn draw_control_points(&self, p: &mut Pen, unit: f32) {
        let w = self.war();
        let g = self.game();
        let m = self.layout.map;
        for i in 0..COUNT {
            let (x, y) = self.project(g.road(i).at());
            if !m.inset(-120.).has((x, y)) {
                continue;
            }
            let post = w.posts[i];
            let danger = w.units.iter().any(|u| {
                u.red && matches!(u.duty, Duty::Take(_) | Duty::Assault) && u.duty.site() == Some(i)
            });
            if self.cam.overview {
                if danger {
                    brackets(p, rect(x - 12., y - 12., 24., 24.), CORAL, 6.);
                }
                continue;
            }
            let (left, cap) = if i == HOME {
                (w.gate(g), War::hq_cap(g))
            } else {
                (w.wall(g, i), War::max_wall(g, i))
            };
            let fraction = left as f32 / cap as f32;
            let blue = g.owns(i);
            let size = if i == HOME {
                102.
            } else if i == FORT {
                111.
            } else {
                75.
            };
            if self.cam.zoom > 0.6 && (i == HOME || i == FORT || left < cap || g.owns(i)) {
                let flag = if blue { 12 } else { 13 };
                if g.places[i].side != Side::Free {
                    sprite(
                        p,
                        flag,
                        x + unit * size * 0.33,
                        y - 0.41 * size * unit,
                        unit * 31.,
                    );
                }
            }
            if fraction < 0.55 {
                let flicker = if self.book.reduced {
                    0.
                } else {
                    (w.step as f32 * 0.13).sin() * 2.8
                };
                sprite(
                    p,
                    9,
                    x - 13. * unit,
                    y - size * 0.42 * unit,
                    unit * (43. + flicker),
                );
                if fraction < 0.25 {
                    sprite(
                        p,
                        9,
                        x + 14. * unit,
                        y - size * 0.32 * unit,
                        unit * (54. - flicker),
                    );
                }
            }
            if post.exhausted > w.step && (self.plan.dest == i || p.hover == Some(Select(i))) {
                let b = rect(x - 49., y + size * 0.31 * unit + 33., 98., 22.);
                p.frame(b, DARK, LINE, 3.);
                p.center(
                    &format!("恢复 {}", duration(w.seconds(post.exhausted))),
                    b,
                    12.,
                    GOLD,
                    Strong,
                );
            }
            if !danger
                && left >= cap
                && post.capture == 0
                && post.raiding == 0
                && i != HOME
                && self.plan.dest != i
            {
                continue;
            }
            let width = (size * unit).clamp(56., 137.);
            let top = y - size * unit * 0.7 - 10.;
            let r = rect(x - width * 0.5, top, width, 6.);
            p.fill(r.inset(-1.5), INK);
            p.bar(
                r,
                fraction,
                if fraction < 0.33 {
                    CORAL
                } else if blue {
                    GREEN
                } else if g.places[i].side == Side::Red {
                    RED
                } else {
                    GOLD
                },
            );
            if post.capture != 0 || post.raiding > 0 {
                let val = post.capture.unsigned_abs().max(post.raiding);
                let b = rect(x - 51., top - 33., 102., 27.);
                let col = if post.capture < 0 { RED } else { SKY };
                p.frame(b, INK, col, 2.);
                p.center(
                    &format!(
                        "{}  {}%",
                        if post.raiding > 0 { "装载" } else { "占领" },
                        val / 10
                    ),
                    b,
                    13.,
                    col,
                    Strong,
                );
                p.bar(rect(b.x, b.y + 24., b.w, 3.), val as f32 / 1000., col);
            }
        }
    }

    fn actor(&self, p: &mut Pen, u: &Unit, (x, y): Point, time: f32, chosen: bool) {
        let unit = self.cam.unit(self.layout);
        let truck = u.kind == 2;
        let w = if truck { 42. } else { 33. } * unit;
        let action = Direct(Control::Actor(u.id));
        let hover = p.hover == Some(action);
        let drag = self
            .orders
            .marquee(self.cursor)
            .is_some_and(|r| !u.red && r.has(self.actor_center(u)));
        let selected = chosen || drag;
        let hit = u.hit != 0 && time - (u.hit as f32) < 3.8;
        let action_age = time - u.fired as f32;
        let hot = u.recent(self.war().step);
        let pulse = if !self.book.reduced && action_age < 3. && u.fired > 0 {
            (action_age * 1.04).sin().abs()
        } else {
            0.
        };
        let color = if u.red {
            CORAL
        } else if selected {
            GREEN
        } else {
            BLUE
        };
        let moving = u.pos != u.prev && !self.book.reduced;
        let cycle = (time * 0.72 + u.id as f32 * 1.1) % 4.;
        let going_back = u.face.1 < 0;
        let flip = if u.face.0 < 0 { 16 } else { 0 };
        let frame = if moving { cycle as usize % 2 } else { 0 };
        let feet = if truck { w * 0.86 } else { w * 0.94 };
        let jump = if moving && !truck {
            (cycle * std::f32::consts::PI).sin().abs() * 0.065 * w
        } else {
            0.
        };
        let is_left = if flip > 0 { -1. } else { 1. };
        let shift = if hit && !self.book.reduced {
            -0.07
        } else {
            pulse * 0.09
        };
        let r = rect(x - w * 0.5 + shift * w * is_left, y - feet - jump, w, w);
        let icon = if selected {
            1
        } else if hover {
            if u.red { 2 } else { 3 }
        } else {
            0
        };
        p.image(
            rect(x - w / 2., y - w * 0.19, w, w * 0.38),
            &p.art.feet[icon],
        );
        if moving && truck {
            let z = cycle * 3. + 6.;
            sprite(p, 8, x - is_left * w * 0.37, y + 2., z * unit);
        }
        if truck {
            let idx = flip + 2 * usize::from(u.red) + usize::from(going_back);
            p.image(r, &p.art.field_fx[idx]);
        } else {
            let idx =
                flip + u.kind * 8 + 4 * usize::from(u.red) + 2 * usize::from(going_back) + frame;
            p.image(r, &p.art.troops[idx]);
        }
        if self.layout.map.has((x, y)) {
            let side = if truck { 0.89 } else { 0.65 };
            p.hit(
                rect(x - w * side / 2., y - feet, w * side, feet + 3.),
                action,
            );
        }
        let width = (w * 0.70).clamp(13., 46.);
        let top = y - feet - 3.;
        // Healthy ranks keep their selection ring. In very large groups,
        // reserve the space above each unit for actual changes in health.
        let dense = self.orders.pick.len() > 24 && self.cam.zoom < 1.45;
        if hot || (selected && !dense) || hover || u.hp < HP[u.kind] || u.red {
            let hp = u.hp as f32 / HP[u.kind] as f32;
            p.fill(
                rect(x - width / 2. - 0.85, top - 0.9, width + 1.7, 4.8),
                INK,
            );
            p.fill(
                rect(x - width / 2., top, (width * hp).max(1.), 2.8),
                if hp < 0.28 { 0xffad48 } else { color },
            );
        }
        if selected && u.group != 0 && self.cam.zoom >= 1.1 && (!dense || hover) {
            let q = rect(x - width * 0.5 - 6., top - 12., 12., 12.);
            p.frame(q, INK, GREEN, 1.);
            p.center(&u.group.to_string(), q, 10., GREEN, Mono);
        }
        if self.war().buff_until > self.war().step && selected && !self.book.reduced {
            let c = [GOLD, SKY, MINT, 0xd5b6ff][self.war().skill];
            let age = (time * 0.1 + u.id as f32 * 0.08).fract();
            p.wash(
                rect(x - w * 0.32, y - w * (0.38 + 0.7 * age), 2.6, 6.),
                c,
                ((1. - age) * 235.) as u8,
            );
            p.wash(
                rect(x + w * 0.32, y - w * (0.22 + 0.7 * age), 2.6, 5.),
                c,
                ((1. - age) * 225.) as u8,
            );
        }
        if u.cargo() > 0 && (truck || hover) {
            sprite(p, 10, x + w * 0.35, top - 3., (w * 0.51).clamp(14., 28.));
        }
        if u.work > 0 {
            let max = match u.duty {
                Duty::Assault => 30.,
                _ => 80.,
            };
            p.bar(
                rect(x - width / 2., top - 5., width, 3.),
                u.work as f32 / max,
                GOLD,
            );
        }
        if hover && !self.orders.dragging() {
            let msg = format!(
                "{}{}   {}   {}%",
                if u.red { "敌" } else { "" },
                UNITS[u.kind],
                u.duty.name(),
                (u.hp * 100).div_ceil(HP[u.kind])
            );
            let tip = rect(
                (x - 72.).clamp(3., self.layout.map.w - 147.),
                (top - 34.).max(self.layout.top + 2.),
                144.,
                24.,
            );
            p.frame(tip, INK, color, 3.);
            p.center(&msg, tip, 12., color, Strong);
        }
    }
    fn impacts(&self, p: &mut Pen, time: f32, s: f32) {
        let w = self.war();
        let m = self.layout.map;
        for shot in &w.shots {
            let (x, y) = self.project(point(shot.from));
            let (a, b) = self.project(point(shot.to));
            let color = if shot.heal {
                MINT
            } else if shot.red {
                0xff8750
            } else {
                0x89e6ff
            };
            let progress = ((time - shot.at as f32 + 3.) / 3.).clamp(0., 1.);
            if !self.book.reduced {
                let arc = |f: f32| {
                    (
                        x + (a - x) * f,
                        y + (b - y) * f - (18. + f * (1. - f) * 94.) * s,
                    )
                };
                for seg in 0..7 {
                    let q = progress - seg as f32 * 0.034;
                    if q < 0. {
                        continue;
                    }
                    let (ax, ay) = arc(q);
                    if m.has((ax, ay)) {
                        p.wash(rect(ax - 1.6, ay - 1.6, 3.2, 3.2), color, 245 - seg * 28);
                    }
                }
                let (ax, ay) = arc(progress);
                p.fill(rect(ax - 1.6, ay - 1.6, 3.2, 3.2), TEXT);
                if progress < 0.52 {
                    sprite(p, 4, x, y - 17. * s, 20. * s);
                }
            }
        }
        let mut tags: Vec<Rect> = Vec::with_capacity(32);
        for v in &w.effects {
            let age = (time - v.at as f32).max(0.);
            if age > 10. {
                continue;
            }
            let (x, y) = self.project(point(v.pos));
            if !m.inset(-68.).has((x, y)) {
                continue;
            }
            let t = (age / 10.).min(1.);
            let heal = matches!(v.style, Spark::Heal | Spark::Repair);
            if !self.book.reduced {
                match v.style {
                    Spark::Wreck | Spark::Down | Spark::Hit | Spark::Breach => {
                        let large = v.style != Spark::Hit;
                        let frame = if large {
                            [5, 6, 6, 7, 7]
                        } else {
                            [4, 5, 5, 8, 8]
                        };
                        if (large || age < 5.) && age < 9. {
                            let size = (if large { 62. } else { 25. }) * s * (1. + t * 0.32);
                            sprite(
                                p,
                                frame[(age * 0.5) as usize],
                                x,
                                y - (18. + t * 12.) * s,
                                size,
                            );
                            for j in 0..if large { 10 } else { 4 } {
                                let f = j as f32 * 2.38 + v.at as f32;
                                let dx = f.sin() * t * size;
                                let dy = f.cos() * t * size + size * t * t * 0.66;
                                p.wash(
                                    rect(x + dx, y - 14. * s + dy, 3., 2.2),
                                    GOLD,
                                    ((1. - t) * 222.) as u8,
                                );
                            }
                        }
                    }
                    Spark::Heal | Spark::Repair | Spark::Load | Spark::Secure => {
                        let c = if heal { GREEN } else { GOLD };
                        ring(p, x, y, (27. + t * 37.) * s, (11. + t * 17.) * s, c);
                        if heal {
                            p.fill(rect(x - 2., y - (25. + 10. * t) * s, 4., 12.), GREEN);
                            p.fill(rect(x - 6., y - (25. + 10. * t) * s + 4., 12., 4.), GREEN);
                        }
                    }
                }
            }
            if v.value == 0 || age >= 9.5 || self.cam.zoom < 0.6 {
                continue;
            }
            let amount = if v.style == Spark::Load {
                v.value
            } else {
                v.value.div_ceil(100)
            };
            let friendly = heal || v.style == Spark::Load;
            let tag = rect(
                x - 20.,
                y - 44. * s - if self.book.reduced { 0. } else { t * 29. },
                40.,
                17.,
            );
            if tags
                .iter()
                .any(|r| (tag.x - r.x).abs() < 41. && (tag.y - r.y).abs() < 18.)
            {
                continue;
            }
            tags.push(tag);
            let col = if friendly {
                GREEN
            } else if v.red {
                GOLD
            } else {
                RED
            };
            p.wash(tag, INK, 189);
            p.center(
                &format!("{}{amount}", if friendly { "+" } else { "−" }),
                tag,
                12.,
                col,
                Mono,
            );
        }
    }
    pub fn field_strip(&self, p: &mut Pen) {
        let w = self.war();
        let m = self.layout.map;
        let base = m.y + m.h;
        if self.orders.pick.is_empty() {
            self.mission(p);
        } else {
            let status = if let Some(aim) = self.orders.aim {
                aim.help()
            } else if self.orders.tracking {
                "正在跟随    ·    P 取消跟随"
            } else {
                "右键下令   ·   Shift 右键加路点   ·   Esc 取消"
            };
            let r = rect(15., base - 53., 340., 37.);
            p.frame(r, DARK, LINE, 4.);
            p.center(
                status,
                r,
                13.,
                if self.orders.aim.is_some() {
                    GOLD
                } else {
                    TEXT
                },
                Strong,
            );
            if self.book.paused {
                p.button(
                    rect(365., base - 53., 117., 37.),
                    Pause,
                    "继续战斗",
                    Gold,
                    14.,
                );
            }
        }
        if let Some(u) = w.threat() {
            let target = u.duty.site().unwrap_or(HOME);
            let desc = if matches!(u.duty, Duty::Retreat(_)) {
                "撤回"
            } else if target == HOME {
                "进攻"
            } else {
                "争夺"
            };
            let banner = rect(15., m.y + 61., 236., 41.);
            let recent = w.step.saturating_sub(w.last_alarm) < 26 && !self.book.reduced;
            let glow = if recent && (w.step / 4).is_multiple_of(2) {
                0x7e3e31
            } else {
                0x542b2d
            };
            p.frame(banner, glow, 0xf38761, 4.);
            p.image(
                rect(banner.x + 6., banner.y + 4., 32., 32.),
                &p.art.field_fx[13],
            );
            p.left(
                &format!("敌军{}{}   ›", desc, SITES[target].name),
                banner.x + 45.,
                banner.y + 20.,
                182.,
                14.,
                TEXT,
                Strong,
            );
            p.hit(banner, Direct(Control::Threat));
        }
    }
}
impl Harbor {
    pub fn base_details(&self, p: &mut Pen, s: f32, dark: f32) {
        let scene = self.layout.map;
        let t = self.motion();
        let paint = |p: &mut Pen, cell_pos: Cell, i: usize, w: f32| {
            let (x, y) = self.project(center(cell_pos));
            if scene.inset(-w * s).has((x, y))
                && !self
                    .game()
                    .camp
                    .iter()
                    .any(|&b| d2(at(b), at(cell_pos)) < 47 * 47)
            {
                sprite(p, i, x, y - w * s * 0.37, w * s);
            }
        };
        paint(p, (46, 92), 14, 47.);
        paint(p, (53, 86), 10, 25.);
        paint(p, (59, 92), 10, 24.);
        for c in [(47, 90), (55, 90), (46, 84), (55, 84), (59, 85), (63, 92)] {
            let (x, y) = self.project(center(c));
            if !scene.inset(-24.).has((x, y)) {
                continue;
            }
            p.wash(rect(x - 2. * s, y, 12. * s, 2. * s), INK, 110);
            p.fill(rect(x - s, y - 13. * s, 2. * s, 14. * s), 0x493e33);
            p.fill(rect(x - 2. * s, y - 14. * s, 5. * s, 4. * s), 0xffce71);
            if dark > 0.1 {
                for k in 1..4 {
                    let w = k as f32 * 6. * s;
                    p.wash(
                        rect(x - w / 2., y - 12. * s - w / 2., w, w),
                        GOLD,
                        (dark * 37.) as u8,
                    );
                }
            }
        }
        if self.book.reduced {
            return;
        }
        // Small wave crests and a boat wake along the west coast.
        for i in 0..56 {
            let x = 401. + (i as f32 * 114.13 + t * 6.).rem_euclid(419.);
            let y = 1445. + (i as f32 * 81.7).rem_euclid(761.);
            if self.game().terrain().tile(cell((x, y))).altitude >= -0.35 {
                continue;
            }
            let (x, y) = self.project((x, y));
            if scene.has((x, y)) {
                p.wash(
                    rect(x, y, 12. * s, 1.5 * s),
                    0xc6ffff,
                    (105. + 91. * (t * 1.6 + i as f32).cos()) as u8,
                );
            }
        }
    }
}
