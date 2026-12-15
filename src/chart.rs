//! The ocean chart lives outside the tactical camera. A direction-independent
//! distance table drives the ships, their wakes, the ETA, and the selection line.
use crate::{
    board::brackets,
    draw::*,
    ui::{Action::*, Harbor, Tab},
};
use Button::*;
use Face::*;
use iron_harbor::{
    combat::FLAGS,
    game::*,
    sea::{LANES, LAST, MODULES, PORTS, PORTS_N, activity, overseas, sea_id},
    world::*,
};

const PAGE: Point = (1536., 1024.);
#[derive(Debug)]
pub struct Chart {
    pub center: Point,
    pub zoom: f32,
    pub last_land: usize,
    pub last_port: Option<usize>,
}
impl Default for Chart {
    fn default() -> Self {
        Self {
            center: (768., 512.),
            zoom: 1.,
            last_land: MILL,
            last_port: None,
        }
    }
}
impl Chart {
    pub fn reset(&mut self) {
        self.center = (768., 512.);
        self.zoom = 1.;
    }
    fn scale(&self, l: Layout) -> f32 {
        (l.map.w / PAGE.0).min(l.map.h / PAGE.1) * self.zoom
    }
    fn image(&self, l: Layout) -> Rect {
        let s = self.scale(l);
        let (x, y) = l.map.mid();
        rect(
            x - self.center.0 * s,
            y - self.center.1 * s,
            PAGE.0 * s,
            PAGE.1 * s,
        )
    }
    fn project(&self, l: Layout, at: Point) -> Point {
        let r = self.image(l);
        let s = self.scale(l);
        (r.x + at.0 * s, r.y + at.1 * s)
    }
    pub fn clamp(&mut self, l: Layout) {
        let s = self.scale(l);
        let dx = (l.map.w / s * 0.5).min(PAGE.0 / 2.);
        let dy = (l.map.h / s * 0.5).min(PAGE.1 / 2.);
        self.center.0 = self.center.0.clamp(dx, PAGE.0 - dx);
        self.center.1 = self.center.1.clamp(dy, PAGE.1 - dy);
    }
    pub fn magnify(&mut self, l: Layout, delta: f32, at: Point) {
        let before = self.scale(l);
        self.zoom = (self.zoom * delta.exp()).clamp(1., 3.25);
        let (cx, cy) = l.map.mid();
        let correction = 1. / before - 1. / self.scale(l);
        self.center.0 += (at.0 - cx) * correction;
        self.center.1 += (at.1 - cy) * correction;
        self.clamp(l);
    }
    pub fn pan(&mut self, l: Layout, begin: Point, base: Point, end: Point) {
        let s = self.scale(l);
        self.center = (
            base.0 + (begin.0 - end.0) / s,
            base.1 + (begin.1 - end.1) / s,
        );
        self.clamp(l);
    }
    pub fn reveal(&mut self, i: usize, l: Layout) {
        if self.zoom > 1.0 && !l.map.inset(92.).has(self.project(l, PORTS[i].label)) {
            self.center = PORTS[i].label;
            self.clamp(l);
        }
    }
}

// Labels move independently from exact world positions. Keep the marker and
// its hit area attached to the hull, even if all four ships leave at once.
#[derive(Default)]
struct Labels {
    reserved: [Rect; PORTS_N + 8],
    used: usize,
}
impl Labels {
    fn overlaps(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
    }
    fn avoid(&mut self, r: Rect) {
        self.reserved[self.used] = r.inset(-3.5);
        self.used += 1;
    }
    fn place(&mut self, map: Rect, (x, y): Point) -> Rect {
        let (w, h) = (106., 25.);
        let bounds = map.inset(5.);
        let mut best = None;
        let mut least = usize::MAX;
        for dy in [-50., 35., -80., 65., -110., 95., -140., 125.] {
            for dx in [0., -62., 62., -118., 118., -175., 175.] {
                let area = rect(
                    (x + dx - w / 2.).clamp(bounds.x, bounds.x + bounds.w - w),
                    (y + dy - h / 2.).clamp(bounds.y + 54., bounds.y + bounds.h - h - 52.),
                    w,
                    h,
                );
                let cost = self.reserved[..self.used]
                    .iter()
                    .filter(|r| Self::overlaps(area, **r))
                    .count();
                if cost < least {
                    best = Some(area);
                    least = cost;
                }
                if cost == 0 {
                    self.avoid(area);
                    return area;
                }
            }
        }
        let area = best.unwrap();
        self.avoid(area);
        area
    }
}

impl Harbor {
    pub fn port_card(&self, p: &mut Pen, i: usize, r: Rect) {
        let w = r.w.max(r.h * 2.);
        let (x, y) = r.mid();
        p.clip(r, |p| {
            p.image(
                rect(x - w * 0.5, y - w * 0.25, w, w * 0.5),
                &p.art.ocean().views[i],
            )
        });
    }
    pub fn atlas(&self, p: &mut Pen) {
        let l = self.layout;
        let m = l.map;
        let g = self.game();
        let art = p.art.ocean();
        let map = self.chart.image(l);
        let selected = self.plan.dest - COUNT;
        let mut labels = Labels::default();
        let t = self.motion();
        p.fill(m, 0x06203a);
        p.image(map, &art.chart);
        for i in 0..4 {
            p.wash(
                rect(m.x, m.y + i as f32 * 14., m.w, 14.),
                INK,
                (118 - 28 * i) as u8,
            );
            p.wash(
                rect(m.x, m.y + m.h - (i + 1) as f32 * 14., m.w, 14.),
                INK,
                (118 - 28 * i) as u8,
            );
        }
        // Deliberately keep the ocean's negative space free of permanent HUD text.
        if !self.book.reduced {
            for i in 0..52 {
                let a = i as f32 * 2.86;
                let pulse = (t * 1.65 + a).sin();
                if pulse < 0.08 {
                    continue;
                }
                let (ox, oy) = [
                    (772., 479.),
                    (1004., 421.),
                    (646., 681.),
                    (798., 793.),
                    (1264., 446.),
                    (345., 244.),
                ][i % 6];
                let (x, y) = self.chart.project(
                    l,
                    (ox + 97. * (a * 3.26).sin(), oy + 31. * (a * 1.75).cos()),
                );
                p.wash(rect(x, y, pulse * 10., 1.5), 0xd3feff, (pulse * 174.) as u8);
                if i % 5 == 2 {
                    p.wash(
                        rect(x + 3., y - 2., 1.4, 6.),
                        0xf1feff,
                        (pulse * 200.) as u8,
                    );
                }
            }
            for i in 0..5 {
                let f = i as f32;
                let (x, y) = self.chart.project(
                    l,
                    (
                        (t * 22. + f * 336.).rem_euclid(1700.) - 60.,
                        395. + (f * 2.2 + t * 0.5).sin() * 146.,
                    ),
                );
                let frame = [12, 13, 14, 13][(i + (t * 5.) as usize) % 4];
                p.image(rect(x - 13., y - 9., 26., 17.), &art.ships[frame]);
            }
            for j in 0..6 {
                let a = (t * 0.16 + j as f32 / 6.).fract();
                let (x, y) = self.chart.project(l, (1380. + a * 130., 533. - a * 93.));
                let d = 3. + a * 7.;
                p.wash(rect(x, y, d, d), 0xf7d0b0, ((1. - a) * 130.) as u8);
            }
        }
        for i in 1..PORTS_N {
            let active = g.dock_holds(i);
            let chosen = i == selected;
            let locked = g.ocean.locked_by(i).is_some();
            if !chosen && active.is_none() && p.hover != Some(Port(i)) {
                continue;
            }
            let color = if locked {
                MUTED
            } else if chosen {
                GOLD
            } else if active.is_some_and(|m| m.leg == Leg::Back) {
                MINT
            } else if active.is_some() {
                SKY
            } else {
                GOLD
            };
            let distance = LANES[i].length() * self.chart.scale(l);
            let count = (distance / 11.).ceil() as usize;
            let dir = if active.is_some_and(|m| m.leg == Leg::Back) {
                -1.
            } else {
                1.
            };
            let offset = if active.is_some() {
                (t * dir * 0.8).rem_euclid(1.)
            } else {
                0.
            };
            for j in 0..count {
                let q = LANES[i].along((j as f32 + offset) / count as f32);
                let (x, y) = self.chart.project(l, q);
                if !m.has((x, y)) {
                    continue;
                }
                p.wash(rect(x - 2.8, y - 2.8, 6., 6.), INK, 176);
                p.fill(rect(x - 1.65, y - 1.65, 3.4, 3.4), color);
            }
        }
        for i in (0..PORTS_N)
            .filter(|&i| i != selected)
            .chain(std::iter::once(selected))
        {
            let port = PORTS[i];
            let now = i == selected;
            let hover = p.hover == Some(Port(i));
            let joined = g.ocean.ports[i].joined;
            let locked = g.ocean.locked_by(i).is_some();
            let hostile = g.ocean.enemy(i);
            let underway = g.dock_holds(i);
            let (x, y) = self.chart.project(l, port.label);
            let (px, py) = self.chart.project(l, port.pier);
            let color = if now {
                GOLD
            } else if locked {
                0xb3bcc0
            } else if joined {
                SKY
            } else if hostile {
                RED
            } else {
                MINT
            };
            if m.has((px, py)) {
                p.hit(rect(px - 18., py - 17., 36., 34.), Port(i));
                let marker = rect(px - 5., py - 5., 10., 10.);
                p.frame(marker, color, SHADOW, 1.);
                if now || hover {
                    let expand = 3. + (t * 3.).sin().abs() * 4.;
                    brackets(p, marker.inset(-expand), color, 6.);
                }
            }
            if !m.inset(-8.).has((x, y)) {
                continue;
            }
            let w = if now || i == LAST { 114. } else { 98. };
            let r = rect((x - w / 2.).clamp(4., m.w - w - 4.), y - 14., w, 28.);
            let bg = if now {
                GOLD
            } else if hover {
                LITE
            } else if locked {
                0x1a2a37
            } else if hostile {
                0x552a2d
            } else if joined {
                0x124961
            } else {
                0x113c3f
            };
            p.wash(r.inset(-2.), SHADOW, 200);
            p.frame(r, bg, color, 3.);
            p.hit(r.inset(-4.), Port(i));
            labels.avoid(r);
            let foreground = if now {
                INK
            } else if locked {
                SOFT
            } else {
                TEXT
            };
            if locked {
                let ax = r.x + 11.;
                p.frame(rect(ax, y - 8., 10., 11.), bg, foreground, 4.);
                p.fill(rect(ax - 2., y - 2., 14., 9.), foreground);
                p.fill(rect(ax + 4., y + 1., 2., 4.), bg);
            } else {
                let icon = if i == 0 {
                    8
                } else if joined {
                    10
                } else if hostile {
                    9
                } else {
                    6
                };
                p.image(rect(r.x + 5., y - 11., 22., 22.), &art.ships[icon]);
            }
            p.left(port.name, r.x + 32., y, w - 33., 14., foreground, Strong);
            if now {
                brackets(p, r.inset(-4.), GOLD, 7.);
            }
            if let Some(march) = underway {
                p.bar(
                    rect(r.x + 2., r.y + r.h - 1., r.w - 4., 3.),
                    march.progress(self.time()),
                    MINT,
                );
            }
        }
        let trips = g.marches.iter().filter(|m| overseas(m.plan.dest));
        for voyage in trips.clone() {
            let (x, y) = self.vessel_point(voyage);
            if m.inset(-30.).has((x, y)) {
                labels.avoid(rect(x - 24., y - 33., 48., 49.));
            }
        }
        for voyage in trips {
            self.vessel(p, voyage, &mut labels);
        }
        let top = m.y + 14.;
        let bottom = m.y + m.h;
        let status = rect(15., top, 200., 39.);
        p.frame(status, DARK, LINE, 4.);
        p.image(rect(21., top + 3., 33., 33.), &p.art.compass);
        p.left(
            &format!("世界地图  {}/11", g.ocean.total()),
            61.,
            top + 19.,
            148.,
            15.,
            TEXT,
            Strong,
        );
        p.button(
            rect(m.w - 294., top, 116., 39.),
            Open(Tab::Drills),
            "指挥演习  X",
            Base,
            14.,
        );
        let yard = rect(m.w - 168., top, 152., 39.);
        p.button(
            yard,
            Open(Tab::Shipyard),
            &format!("船坞   /   {} 航印", g.ocean.tickets),
            if g.ocean.tickets >= 3 { Gold } else { Active },
            14.,
        );
        p.button(
            rect(15., bottom - 53., 132., 39.),
            Open(Tab::Map),
            "‹   返回战区",
            Base,
            14.,
        );
        let zoom = format!("{:.0}%", self.chart.zoom * 100.);
        let zoom_x = 215. + (m.w - 509. - 154.) * 0.5;
        p.button(rect(zoom_x, top, 39., 39.), ChartZoom(-1), "−", Base, 18.);
        p.button(
            rect(zoom_x + 44., top, 66., 39.),
            ChartReset,
            &zoom,
            Quiet,
            13.,
        );
        p.button(
            rect(zoom_x + 115., top, 39., 39.),
            ChartZoom(1),
            "+",
            Base,
            18.,
        );
        let key = rect(m.w * 0.5 - 178., bottom - 51., 356., 34.);
        if selected == 10 || g.dock_holds(10).is_some() {
            return;
        }
        if g.marches.iter().filter(|m| overseas(m.plan.dest)).any(|v| {
            let point = LANES[v.plan.dest - COUNT].along(v.position(self.time()));
            key.inset(-32.).has(self.chart.project(l, point))
        }) {
            return;
        }
        p.frame(key, DARK, LINE, 3.);
        for (i, (s, col)) in [
            ("已通航", SKY),
            ("商港", MINT),
            ("敌港", RED),
            ("未解锁", MUTED),
        ]
        .into_iter()
        .enumerate()
        {
            let dx = key.x + 18. + i as f32 * 84.;
            p.fill(rect(dx, key.y + 13., 9., 9.), col);
            p.left(s, dx + 16., key.y + 17., 57., 13., TEXT, Strong);
        }
    }
    fn vessel_point(&self, m: &March) -> Point {
        let world = LANES[m.plan.dest - COUNT].along(m.position(self.time()));
        self.chart.project(self.layout, world)
    }
    fn vessel(&self, p: &mut Pen, m: &March, labels: &mut Labels) {
        let i = m.plan.dest - COUNT;
        let route = &LANES[i];
        let ratio = m.position(self.time());
        let dir = if m.leg == Leg::Back { -1. } else { 1. };
        let point = route.along(ratio);
        let (x, y) = self.chart.project(self.layout, point);
        if !self.layout.map.inset(-30.).has((x, y)) {
            return;
        }
        let fwd = route.along(ratio + dir * 0.012);
        let dx = fwd.0 - point.0;
        let dy = fwd.1 - point.1;
        let art = p.art.ocean();
        let ship = if dy.abs() > dx.abs() * 1.6 {
            &art.ships[if dy > 0. { 2 } else { 3 }]
        } else if dx < 0. {
            &art.west
        } else if dy > dx * 0.46 {
            &art.ships[1]
        } else {
            &art.ships[0]
        };
        if m.leg != Leg::Work {
            let ease = (self.motion() * 3.0).fract();
            for k in 0..14 {
                let d = k as f32 + ease;
                let extent = d * 0.007;
                let q = route.along(ratio - dir * extent);
                let (ax, ay) = self.chart.project(self.layout, q);
                let alpha = ((1. - d / 15.) * 195.) as u8;
                for sign in [-1., 1.] {
                    let amp = sign * (4. + 0.65 * d);
                    let len = dx.hypot(dy).max(1.);
                    p.wash(
                        rect(ax + dy / len * amp, ay - dx / len * amp, 5., 2.),
                        0xb9fffe,
                        alpha,
                    );
                }
            }
        }
        let bob = (self.motion() * 2.3 + i as f32).sin() * 1.3;
        p.wash(rect(x - 22., y + 10., 45., 6.), SHADOW, 138);
        p.image(rect(x - 26., y - 32. + bob, 52., 52.), ship);
        let map = self.layout.map;
        if map.has((x, y)) {
            let label = labels.place(map, (x, y));
            let offer = m.can_divert(self.game().time);
            let act = if self.game().live_at(m.plan.dest).is_some() {
                Watch(m.id)
            } else {
                Port(i)
            };
            let selected = self.plan.dest == m.plan.dest || p.hover == Some(act);
            let color = if selected || offer {
                GOLD
            } else if m.leg == Leg::Back {
                MINT
            } else {
                SKY
            };
            let (lx, ly) = label.mid();
            let end = (x.clamp(label.x + 9., label.x + label.w - 9.), ly);
            let count = (distance((x, y - 14.), end) / 6.).ceil() as usize;
            for j in 0..count {
                let t = j as f32 / count as f32;
                let ax = x + (end.0 - x) * t;
                let ay = y - 14. + (end.1 - y + 14.) * t;
                p.wash(rect(ax - 1., ay - 1., 2.4, 2.4), color, 210);
            }
            let bg = if offer { GOLD } else { INK };
            p.frame(label, bg, if offer { TEXT } else { color }, 3.);
            p.left(
                PORTS[i].name,
                label.x + 6.,
                ly,
                54.,
                12.,
                if offer { INK } else { TEXT },
                Strong,
            );
            let msg = if offer {
                "委托".to_string()
            } else {
                duration(m.until - self.game().time)
            };
            p.right(
                &msg,
                lx + label.w * 0.5 - 6.,
                ly,
                39.,
                12.,
                if offer { INK } else { color },
                if offer { Strong } else { Mono },
            );
            p.hit(rect(x - 25., y - 33., 50., 49.), act);
            p.hit(label.inset(-1.), act);
        }
    }
    pub fn port_heading(&self, p: &mut Pen, r: Rect, i: usize) {
        let g = self.game();
        let ocean = &g.ocean;
        let (name, col) = if ocean.locked_by(i).is_some() {
            ("未解锁", SOFT)
        } else if ocean.ports[i].joined {
            ("已通航", SKY)
        } else if ocean.enemy(i) {
            ("敌港", RED)
        } else {
            ("商港", MINT)
        };
        let tag = rect(r.x + 13., r.y + 11., 66., 25.);
        p.frame(tag, INK, col, 2.);
        p.center(name, tag, 12., col, Strong);
        let x = r.x + 15.;
        let y = r.y + r.h;
        p.left(PORTS[i].name, x, y - 27., 150., 23., TEXT, Strong);
        let msg = if let Some(march) = g.dock_holds(i) {
            march.phase().into()
        } else if !ocean.enemy(i) && ocean.ports[i].cooldown > g.time {
            format!("补货 {}", duration(ocean.ports[i].cooldown - g.time))
        } else if ocean.ports[i].surveyed > g.time && ocean.enemy(i) {
            format!("守备 −20%  {}", duration(ocean.ports[i].surveyed - g.time))
        } else {
            format!("{}   /   {}%", g.wind(i).name(), g.wind(i).factor())
        };
        p.right(&msg, r.x + r.w - 16., y - 23., 157., 13., TEXT, Strong);
        p.button(
            rect(r.x + r.w - 84., r.y + 9., 70., 30.),
            Open(Tab::Shipyard),
            "详情  ›",
            Quiet,
            13.,
        );
    }
    pub fn locked_port(&self, p: &mut Pen, r: Rect, i: usize, need: usize) {
        let (x, y, w) = (r.x, r.y, r.w);
        let port = PORTS[i];
        let g = self.game();
        p.left(port.coast, x, y + 19., w, 16., GOLD, Strong);
        p.left(port.note, x, y + 52., w, 13., TEXT, Body);
        p.rule(x, y + 79., w);
        p.left("先开通以下港口", x, y + 110., w, 14., SOFT, Strong);
        for (k, &idx) in port.needs.iter().enumerate() {
            let cy = y + 137. + k as f32 * 49.;
            let done = g.ocean.ports[idx].joined;
            p.button(
                rect(x, cy, w, 42.),
                Port(idx),
                &format!(
                    "{}    {}     ›",
                    PORTS[idx].name,
                    if done { "已完成" } else { "前往" }
                ),
                if done { Quiet } else { Base },
                14.,
            );
        }
        if port.rating > 0 {
            p.left(
                &format!(
                    "驻守   {}    /    战力 {}",
                    FLAGS[port.rival],
                    g.defense(sea_id(i))
                ),
                x,
                y + r.h - 116.,
                w,
                14.,
                RED,
                Strong,
            );
        } else {
            p.left(
                &format!(
                    "商港   ·   {}换{}",
                    GOODS[g.exchange_good(i)],
                    GOODS[port.specialty]
                ),
                x,
                y + r.h - 116.,
                w,
                14.,
                SKY,
                Strong,
            );
        }
        p.left(
            &format!("通航后每分钟获得 {} {}", port.rate, GOODS[port.specialty]),
            x,
            y + r.h - 82.,
            w,
            13.,
            MINT,
            Body,
        );
        p.button(
            rect(x, y + r.h - 49., w, 49.),
            Port(need),
            &format!("前往{}    ›", PORTS[need].name),
            Gold,
            15.,
        );
    }
    pub fn at_sea(&self, p: &mut Pen, m: &March, r: Rect) {
        let g = self.game();
        let (x, y, w) = (r.x, r.y, r.w);
        let o = m.plan.officer;
        p.portrait(o, rect(x + 1., y + 4., 59., 59.), GOLD);
        p.left(
            &format!("{}  /  {}", OFFICERS[o], activity(m.plan)),
            x + 76.,
            y + 19.,
            w - 76.,
            16.,
            TEXT,
            Strong,
        );
        p.left(m.phase(), x + 76., y + 47., 114., 14., SKY, Strong);
        p.right(
            &duration(m.until - g.time),
            x + w,
            y + 47.,
            104.,
            16.,
            TEXT,
            Mono,
        );
        p.bar(rect(x, y + 81., w, 7.), m.progress(self.time()), MINT);
        p.left("预计回港", x, y + 115., 154., 14., SOFT, Strong);
        p.right(
            &duration(m.eta() - g.time),
            x + w,
            y + 115.,
            139.,
            17.,
            TEXT,
            Mono,
        );
        for (i, n) in m.plan.crew.iter().enumerate() {
            let a = x + w * i as f32 / 3.;
            p.icon(i + 4, a + 14., y + 157., 30.);
            p.left(&format!("× {n}"), a + 33., y + 157., 60., 14., TEXT, Strong);
        }
        p.rule(x, y + 185., w);
        if m.can_divert(g.time) {
            p.left("海上委托   ·   二选一", x, y + 211., w, 16., GOLD, Strong);
            p.left(
                "也可以保持航向，维持原到港时间。",
                x,
                y + 238.,
                w,
                13.,
                SOFT,
                Body,
            );
            p.button(
                rect(x, y + 265., w, 41.),
                Passage(m.id, iron_harbor::sea::Passage::Tow),
                "拖带渔船    +16 秒   /   +1 航印",
                Active,
                14.,
            );
            p.button(
                rect(x, y + 315., w, 41.),
                Passage(m.id, iron_harbor::sea::Passage::Current),
                "借助洋流    −8 油   /   返程 −30%",
                Base,
                14.,
            );
        } else {
            p.image(
                rect(x + (w - 112.) / 2., y + 195., 112., 112.),
                &p.art.ocean().ships[5],
            );
            let msg = if m.leg == Leg::Back && m.carried != [0; 4] {
                cargo_text(m.carried)
            } else if let Some(evt) = m.passage {
                match evt {
                    iron_harbor::sea::Passage::Tow => "已接受拖带委托".into(),
                    iron_harbor::sea::Passage::Current => "已改走快速返航航线".into(),
                }
            } else if m.plan.order == Order::Survey {
                "侦航结束后将收到守备报告".into()
            } else if m.leg == Leg::Out {
                "完成四分之一去程后可接委托".into()
            } else {
                "货物在抵达母港后入库".into()
            };
            p.center(&msg, rect(x, y + 316., w, 30.), 13., MINT, Body);
        }
        let bottom = y + r.h;
        if m.leg != Leg::Back {
            p.button(
                rect(x, bottom - 98., w, 41.),
                Recall(m.id),
                "提前召回",
                Quiet,
                14.,
            );
        }
        p.button(
            rect(x, bottom - 49., w, 49.),
            Open(Tab::Orders),
            "查看全部队伍",
            Gold,
            15.,
        );
    }

    pub fn yard_dialog(&self, p: &mut Pen) {
        let l = self.layout;
        let g = self.game();
        let ocean = &g.ocean;
        let i = if overseas(self.plan.dest) {
            self.plan.dest - COUNT
        } else {
            g.initial_port()
        };
        let port = PORTS[i];
        let all = rect(0., 0., l.w, l.h);
        let r = rect((l.w - 890.) / 2., (l.h - 596.) / 2., 890., 596.);
        let x = r.x + 24.;
        let y = r.y + 76.;
        p.wash(all, SHADOW, 191);
        p.hit(all, Backdrop);
        p.hit(r, Surface);
        p.frame(r.inset(-3.), INK, SHADOW, 6.);
        p.frame(r, PANEL, LINE, 4.);
        p.fill(rect(r.x + 2., r.y + 2., r.w - 4., 54.), DARK);
        p.image(rect(x, r.y + 12., 35., 35.), &p.art.ocean().ships[8]);
        p.left("远洋船坞", x + 49., r.y + 29., 200., 21., TEXT, Strong);
        p.right(
            &format!(
                "{} / 11  港     已返航 {} 次     航印  {}",
                ocean.total(),
                ocean.voyages,
                ocean.tickets
            ),
            r.x + r.w - 84.,
            r.y + 29.,
            466.,
            15.,
            GOLD,
            Strong,
        );
        p.button(
            rect(r.x + r.w - 54., r.y + 11., 37., 37.),
            Close,
            "×",
            Quiet,
            20.,
        );
        let w = 313.;
        self.port_card(p, i, rect(x, y, w, 159.));
        p.left(port.name, x, y + 185., 160., 20., TEXT, Strong);
        p.right(port.coast, x + w, y + 185., 160., 13., SKY, Strong);
        let route_text = if ocean.ports[i].joined {
            format!("航线已开通   ·   累计返航 {} 次", ocean.ports[i].calls)
        } else if ocean.ports[i].reserve.is_some() {
            "守军保留战损，每分钟逐步归队。".into()
        } else {
            port.note.to_string()
        };
        p.left(&route_text, x, y + 217., w, 13., SOFT, Body);
        if ocean.enemy(i) {
            let crew = g.site_force(sea_id(i), g.time).start;
            p.left(
                &format!("{}   ·   守备 {}", FLAGS[port.rival], g.defense(sea_id(i))),
                x,
                y + 251.,
                w,
                14.,
                RED,
                Strong,
            );
            p.left(
                &format!("卫队 {}   工兵 {}   卡车 {}", crew[0], crew[1], crew[2]),
                x,
                y + 277.,
                w,
                14.,
                TEXT,
                Body,
            );
        } else {
            p.left(
                &format!(
                    "出口 {}     换回 {}",
                    GOODS[g.exchange_good(i)],
                    GOODS[port.specialty]
                ),
                x,
                y + 251.,
                w,
                14.,
                SKY,
                Strong,
            );
            p.left(
                &format!("通航后每分钟获得 {} {}", port.rate, GOODS[port.specialty]),
                x,
                y + 277.,
                w,
                14.,
                MINT,
                Strong,
            );
        }
        p.rule(x, y + 302., w);
        for (k, s) in [
            "首次通商或夺港成功可开通该港。",
            "首航归港获得 3 航印，复航获得 1 枚。",
            "航印可升级船舱，所有船队共享。",
            "解放沉星要塞后，通航产量提升 50%。",
        ]
        .iter()
        .enumerate()
        {
            p.left(s, x, y + 326. + k as f32 * 25., w, 13.5, TEXT, Body);
        }
        let goto = ocean.locked_by(i).unwrap_or_else(|| g.initial_port());
        p.button(
            rect(x, y + 444., w, 47.),
            Port(goto),
            &format!("定位{}  ›", PORTS[goto].name),
            Base,
            15.,
        );
        let a = x + 338.;
        let rw = r.w - 386.;
        for (k, &(title, effect)) in MODULES.iter().enumerate() {
            let b = y + k as f32 * 114.;
            let level = ocean.fittings[k];
            p.frame(rect(a, b, rw, 104.), DARK, LINE, 3.);
            p.image(
                rect(a + 12., b + 21., 59., 59.),
                &p.art.ocean().ships[[5, 6, 11][k]],
            );
            p.left(title, a + 85., b + 22., 100., 17., TEXT, Strong);
            p.left(
                &format!("Lv.{}", level),
                a + 173.,
                b + 22.,
                87.,
                13.,
                GOLD,
                Mono,
            );
            p.left(effect, a + 85., b + 51., 263., 13., SOFT, Body);
            for n in 0..3 {
                p.fill(
                    rect(a + 85. + n as f32 * 60., b + 75., 54., 6.),
                    if n < level { GOLD } else { LINE },
                );
            }
            let cost = ocean.price(k);
            let text = if level == 3 {
                "已满级".into()
            } else {
                format!("升级  ·  {cost} 航印")
            };
            p.button(
                rect(a + rw - 151., b + 30., 137., 45.),
                Fit(k),
                &text,
                if level == 3 || cost > ocean.tickets {
                    Disabled
                } else {
                    Gold
                },
                14.,
            );
        }
        p.left("海运供给  /  分", a, y + 367., 217., 16., GOLD, Strong);
        let income = g.sea_income();
        for (k, value) in income.iter().enumerate() {
            let left = a + k as f32 * rw / 4.;
            p.icon(k, left + 16., y + 408., 30.);
            p.left(
                &format!("+{value}"),
                left + 37.,
                y + 408.,
                69.,
                16.,
                MINT,
                Mono,
            );
        }
        let weather = if ocean.ports[LAST].joined {
            "群海通航  ·  供给增产 50%".to_string()
        } else {
            format!(
                "风向将在 {} 后变化，已出航船队不受影响",
                duration(180 - g.time % 180)
            )
        };
        p.left(&weather, a, y + 468., rw, 14., SOFT, Body);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concurrent_arrivals_leave_every_countdown_clickable() {
        for (w, h) in [(960., 640.), (1440., 900.), (2560., 1440.)] {
            let l = Layout::from_window(w, h);
            let chart = Chart::default();
            for step in 0..=100 {
                let mut labels = Labels::default();
                for p in PORTS {
                    let (x, y) = chart.project(l, p.label);
                    labels.avoid(rect(
                        (x - 57.).clamp(4., l.map.w - 118.),
                        y - 14.,
                        114.,
                        28.,
                    ));
                }
                let hulls =
                    [3, 1, 2, 4].map(|i| chart.project(l, LANES[i].along(step as f32 / 100.)));
                for (x, y) in hulls {
                    labels.avoid(rect(x - 24., y - 33., 48., 49.));
                }
                let plates = hulls.map(|p| labels.place(l.map, p));
                for (i, plate) in plates.iter().enumerate() {
                    assert!(l.map.has(plate.mid()));
                    assert!(
                        plates[..i]
                            .iter()
                            .all(|&other| !Labels::overlaps(*plate, other)),
                        "{step} {plates:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn chart_never_stretches_and_the_cursor_stays_anchored() {
        for (width, height) in [(960., 640.), (1440., 900.), (3440., 1440.), (1024., 1400.)] {
            let l = Layout::from_window(width, height);
            let mut chart = Chart::default();
            chart.clamp(l);
            let frame = chart.image(l);
            assert!((frame.w / frame.h - 1.5).abs() < 0.001);
            assert!(frame.w <= l.map.w + 0.01 && frame.h <= l.map.h + 0.01);
            for port in PORTS {
                assert!(l.map.has(chart.project(l, port.label)));
                assert!(l.map.has(chart.project(l, port.pier)));
            }
            let anchor = chart.project(l, (738., 506.));
            chart.magnify(l, 1.3, anchor);
            assert_eq!(chart.zoom, 3.25);
            let pt = chart.project(l, (738., 506.));
            assert!(distance(pt, anchor) < 0.01);
            chart.pan(l, anchor, chart.center, (4000., -2000.));
            assert!(chart.center.0 >= 0. && chart.center.1 <= PAGE.1);
            chart.reset();
            assert_eq!(chart.image(l).w, frame.w);
        }
    }
}
