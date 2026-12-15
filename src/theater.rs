use crate::{
    board::brackets,
    camera::Camera,
    draw::*,
    ui::{Action::*, Harbor, Tab},
};
use Button::*;
use Face::*;
use iron_harbor::{game::*, sea::overseas, terrain::*, world::*};

impl Harbor {
    pub fn terrain(&self, p: &mut Pen) {
        let l = self.layout;
        let g = self.game();
        let scene = l.map;
        p.fill(scene, 0x0b212d);
        let map_area = self.cam.area(l);
        let unit = self.cam.unit(l);
        if self.cam.overview || self.cam.zoom < 0.63 {
            p.image(map_area, &self.ground.distant);
        } else {
            p.image(map_area, &self.ground.ground);
            self.vegetation(p, unit);
        }
        // Buildings, roads and hit areas use exactly the same world-to-screen transform.
        for (i, site) in SITES.iter().enumerate() {
            let (x, y) = self.project(g.road(i).at());
            let width = site_size(i) * unit;
            if !scene.inset(-width).has((x, y)) {
                continue;
            }
            let icon = match site.card {
                0 => 0,
                1 => 8,
                2 => 9,
                3 => 10,
                4 => 11,
                5 => 12,
                6 => 13,
                7 => 7,
                8 => 14,
                10 => 15,
                _ => 0,
            };
            let span = rect(x - width / 2., y - width * 0.68, width, width);
            self.grounding(p, x, y, width);
            if i == 11 {
                p.image(span, &p.art.scenery[12]);
            } else {
                p.image(span, &p.scene.buildings[icon]);
            }
            if !self.cam.overview && matches!(site.card, 1 | 3 | 4 | 5 | 6) {
                self.smoke(p, x + width * 0.19, y - width * 0.41, unit);
            }
        }
        if !self.cam.overview {
            for (i, &c) in g.camp.iter().enumerate().skip(1) {
                let (x, y) = self.project(center(c));
                let width = 70. * unit;
                if !scene.inset(-width).has((x, y)) {
                    continue;
                }
                self.grounding(p, x, y, width);
                p.image(
                    rect(x - width * 0.5, y - width * 0.67, width, width),
                    &p.scene.buildings[i],
                );
                if i == 3 {
                    self.smoke(p, x + width * 0.32, y - width * 0.57, unit);
                }
            }
        }
        let minute = (g.time + 480) % 1440;
        let darkness = ((minute as f32 - 750.).abs() - 300.).clamp(0., 200.) / 200.;
        p.wash(map_area, 0x081934, (darkness * 97.) as u8);
        if !self.book.reduced && !self.cam.overview {
            let t = self.motion();
            if g.winter {
                for i in 0..75 {
                    let x = (i as f32 * 73.37 + t * 7.5 + 3. * (i as f32 + t * 0.8).sin())
                        .rem_euclid(scene.w);
                    let y =
                        (i as f32 * 59.11 + t * (14. + (i % 3) as f32 * 3.)).rem_euclid(scene.h);
                    let d = 1. + (i % 3) as f32 * 0.7;
                    p.wash(rect(x, scene.y + y, d, d), 0xfeffff, 210);
                }
            }
            for (i, &c) in g.camp.iter().enumerate() {
                let (x, y) = self.project(center(c));
                if !scene.has((x, y)) {
                    continue;
                }
                if darkness > 0.28 {
                    for k in [0., 8., 16.] {
                        p.wash(
                            rect(x + unit * (k - 12.), y - 7. * unit, 3. * unit, 3. * unit),
                            GOLD,
                            (darkness * 230.) as u8,
                        );
                    }
                }
                if i == 0 && (t * 2.5).sin() > 0.4 {
                    p.fill(
                        rect(x + 28. * unit, y - 66. * unit, 4. * unit, 4. * unit),
                        RED,
                    );
                }
            }
        }
        if self.tab != Tab::Build && !self.cam.overview {
            self.base_details(p, unit, darkness);
        }
        let dest = self.plan.dest;
        if dest != HOME
            && self.orders.pick.is_empty()
            && self.labels
            && self.tab == Tab::Map
            && !g.marches.iter().any(|m| m.plan.dest == dest)
        {
            self.route(p, dest, GOLD, 0.);
        }
        for m in g.marches.iter().filter(|m| !overseas(m.plan.dest)) {
            let back = m.leg == Leg::Back;
            self.route(
                p,
                m.plan.dest,
                if back { MINT } else { SKY },
                if back { -1. } else { 1. },
            );
        }
        for i in (0..COUNT)
            .filter(|&i| i != dest)
            .chain(std::iter::once(dest))
        {
            self.marker(p, i);
        }
        if !self.cam.overview {
            self.camp_markers(p);
        }
        for m in g.marches.iter().filter(|m| !overseas(m.plan.dest)) {
            self.convoy(p, m);
        }
        if let Some((_, _, _, path)) = &self.incoming
            && let Some(t) = g.threat
        {
            let duration = if g.hard { 90. } else { 135. };
            let pct = (1. - (t.due as f64 - self.time()) as f32 / duration).clamp(0., 1.);
            self.paint_route(p, path, RED, 1.);
            let point = path.along(pct);
            let (x, y) = self.project(point);
            if scene.has((x, y)) {
                if !self.cam.overview {
                    p.image(rect(x - 26., y - 26., 52., 52.), &p.art.units[13]);
                    let tag = rect(x - 41., y - 46., 82., 24.);
                    p.frame(tag, 0x682b2b, RED, 3.);
                    p.center(&format!("敌军 {}", t.power), tag, 13., TEXT, Strong);
                    p.hit(rect(x - 41., y - 46., 82., 90.), Jump(t.site));
                } else {
                    p.frame(rect(x - 5., y - 5., 10., 10.), RED, INK, 2.);
                }
            }
        }
        if self.tab != Tab::Build {
            self.draw_field(p);
        }
        if self.relocating {
            self.preview_lot(p);
        }
        self.map_controls(p);
    }
    fn vegetation(&self, p: &mut Pen, unit: f32) {
        let l = self.layout;
        let tl = self.cam.world(l, (l.map.x, l.map.y));
        let br = self.cam.world(l, (l.map.w, l.map.y + l.map.h));
        let features = &self.ground.objects;
        let start = features.partition_point(|f| f.center.1 < tl.1 - 25.);
        let end = features.partition_point(|f| f.center.1 <= br.1 + 214.);
        for f in &features[start..end] {
            if f.center.0 < tl.0 - f.size / 2. || f.center.0 > br.0 + f.size / 2. {
                continue;
            }
            if (f.center.0 - 1020.).abs() < 336.
                && (f.center.1 - 1760.).abs() < 340.
                && self
                    .game()
                    .camp
                    .iter()
                    .any(|&c| distance(center(c), f.center) < 43.)
            {
                continue;
            }
            let (x, y) = self.project(f.center);
            let s = f.size * unit;
            p.image(rect(x - s / 2., y - s * 0.90, s, s), &p.art.scenery[f.icon]);
        }
    }
    fn smoke(&self, p: &mut Pen, x: f32, y: f32, unit: f32) {
        if self.book.reduced || unit < 0.48 {
            return;
        }
        for i in 0..5 {
            let t = (self.motion() * 0.33 + i as f32 * 0.2).fract();
            let size = (3. + t * 6.) * unit;
            p.wash(
                rect(x + unit * t * t * 22., y - t * 37. * unit, size, size),
                TEXT,
                ((1. - t) * 144.) as u8,
            );
        }
    }
    fn grounding(&self, p: &mut Pen, x: f32, y: f32, w: f32) {
        for i in 0..4 {
            let opaque = (i * 13 + 47) as u8;
            p.wash(
                rect(
                    x - w * 0.48 + w * i as f32 * 0.048,
                    y + w * 0.04 - w * 0.019 * i as f32,
                    w * (1.04 - i as f32 * 0.083),
                    w * (0.19 + i as f32 * 0.048),
                ),
                0x222337,
                opaque,
            );
        }
    }
    fn convoy(&self, p: &mut Pen, m: &March) {
        let site = self.game().road(m.plan.dest);
        let pos = m.position(self.time());
        let (x, y) = self.project(site.along(pos));
        if !self.layout.map.inset(-32.).has((x, y)) {
            return;
        }
        let mark = if m.leg == Leg::Back { MINT } else { SKY };
        if self.cam.overview {
            p.frame(rect(x - 4., y - 4., 8., 8.), mark, INK, 1.);
            return;
        }
        if let Some(b) = self.game().live_at(m.plan.dest) {
            let tag = rect(x - 45., y - 35., 90., 27.);
            p.button(tag, Watch(b.id), "交战中  ›", Danger, 13.);
            return;
        }
        if m.leg == Leg::Work {
            let bar = rect(x - 31., y - 19., 62., 6.);
            p.fill(bar.inset(-2.), SHADOW);
            p.bar(bar, m.progress(self.time()), MINT);
        } else {
            let next = site.along(pos + if m.leg == Leg::Out { 0.002 } else { -0.002 });
            let here = site.along(pos);
            let w = 37. * self.cam.unit(self.layout);
            let bounce = if self.book.reduced {
                0.
            } else {
                (self.motion() * 13.).sin().round()
            };
            p.wash(
                rect(x - w * 0.44, y + w * 0.12, w * 0.9, w * 0.14),
                SHADOW,
                154,
            );
            p.image(
                rect(x - w / 2., y - w * 0.29 + bounce, w, w * 13. / 28.),
                if next.0 < here.0 {
                    &p.art.truck_left
                } else {
                    &p.art.truck
                },
            );
            let badge = rect(x - 11., y - w * 0.3 - 16., 22., 15.);
            p.frame(badge, INK, mark, 2.);
            p.center(
                &format!("{:02}", m.plan.officer + 1),
                badge,
                10.,
                mark,
                Mono,
            );
        }
        if self.layout.map.has((x, y)) {
            p.hit(rect(x - 19., y - 22., 38., 36.), Open(Tab::Orders));
        }
    }
    fn route(&self, p: &mut Pen, i: usize, c: u32, direction: f32) {
        self.paint_route(p, self.game().road(i), c, direction);
    }
    fn paint_route(&self, p: &mut Pen, data: &Route, c: u32, direction: f32) {
        let n = (data.length() * self.cam.unit(self.layout)
            / if self.cam.overview { 7. } else { 13. })
        .ceil() as usize;
        let shift = (self.motion() * direction * 0.82).rem_euclid(1.);
        for k in 1..n {
            let (x, y) = self.project(data.along((k as f32 + shift) / n as f32));
            if !self.layout.map.has((x, y)) {
                continue;
            }
            p.wash(rect(x - 2.8, y - 2.8, 5.6, 5.6), INK, 183);
            p.fill(rect(x - 1.55, y - 1.55, 3.1, 3.1), c);
        }
    }
    fn marker(&self, p: &mut Pen, i: usize) {
        let g = self.game();
        let site = &SITES[i];
        let side = g.places[i].side;
        let selected = i == self.plan.dest
            && self.tab != Tab::Build
            && self.orders.pick.is_empty()
            && i != HOME;
        let hover = p.hover == Some(Select(i));
        let danger = g.threat.is_some_and(|t| t.site == i)
            || self.war().units.iter().any(|u| {
                u.red
                    && u.duty.site() == Some(i)
                    && !matches!(u.duty, iron_harbor::field::Duty::Retreat(_))
            });
        let m = self.layout.map;
        let (x, y) = self.project(g.road(i).at());
        if !m.has((x, y)) {
            return;
        }
        let col = if danger {
            RED
        } else if selected {
            GOLD
        } else {
            side_color(side)
        };
        let unit = self.cam.unit(self.layout);
        let w = site_size(i) * unit;
        let hit = rect(x - w * 0.5, y - w * 0.68, w, w);
        if i != HOME || self.tab != Tab::Build {
            p.hit(hit.inset(-4.), Select(i));
        }
        if selected || hover || danger {
            let glow = if self.book.reduced {
                0.
            } else {
                (self.motion() * 2.8).sin() * 1.3
            };
            let focus = hit.inset(-3. - glow);
            brackets(p, focus.inset(-1.6), INK, 11.);
            brackets(p, focus, col, 9.);
        }
        if !selected && !hover && !danger {
            if self.tab == Tab::Build {
                return;
            }
            if !self.labels
                || self.cam.zoom < 0.62 && i != FORT && i != HOME
                || self.cam.overview && !matches!(i, HOME | FORT)
            {
                let mark = if side == Side::Free {
                    0xe9c37d
                } else {
                    side_color(side)
                };
                p.frame(rect(x - 4., y + 0.28 * w, 8., 7.), mark, INK, 1.);
                return;
            }
        }
        let cw = if selected || i == HOME || i == FORT {
            100.
        } else {
            87.
        };
        let mut y_label = (y + w * 0.31 + 5.).min(m.y + m.h - 29.);
        if i == HOME && self.tab != Tab::Build && !self.cam.overview {
            y_label = (y - w * 0.68 - 43.).max(m.y + 2.);
            if self.cam.zoom < 0.73 {
                y_label = (y - w * 0.68 - 80.).max(m.y + 2.);
            }
        }
        if !self.cam.overview {
            let radar = Camera::radar(self.layout);
            if (self.radar_visible && x + cw / 2. > radar.x - 6. && y_label + 27. > radar.y - 6.)
                || (x - cw / 2. < 340. && y_label + 27. > m.y + m.h - 81.)
            {
                y_label = (y - w * 0.68 - 29.).max(m.y + 2.);
            }
        }
        let r = rect((x - cw / 2.).clamp(2., m.w - cw - 2.), y_label, cw, 24.);
        let bg = if selected {
            GOLD
        } else if hover {
            LITE
        } else {
            match side {
                Side::Red => 0x572c2a,
                Side::Blue => 0x12475a,
                Side::Free => 0x172e30,
            }
        };
        let edge = if selected {
            0xffefb9
        } else if side == Side::Free {
            0x8faca2
        } else {
            col
        };
        p.wash(r.inset(-1.7), SHADOW, 192);
        p.frame(r, bg, edge, 3.);
        p.hit(r, Select(i));
        if side == Side::Free {
            p.icon(site.resource, r.x + 13., r.y + 12., 18.);
        } else {
            let color = if selected { INK } else { side_color(side) };
            let (a, b) = (r.x + 8., r.y + 5.);
            p.fill(rect(a, b, 2., 15.), color);
            p.fill(rect(a + 2., b + 1., 10., 7.), color);
        }
        p.left(
            site.name,
            r.x + 25.,
            r.y + 12.,
            cw - 25.,
            13.,
            if selected { INK } else { TEXT },
            Strong,
        );
        if i == HOME || i == FORT {
            p.right(
                if i == HOME { "HQ" } else { "V" },
                r.x + cw - 7.,
                r.y + 12.,
                24.,
                10.5,
                if selected { INK } else { col },
                Mono,
            );
        }
        if danger {
            p.frame(rect(r.x + cw - 6., r.y - 8., 18., 17.), 0xc14438, TEXT, 2.);
            p.center(
                "!",
                rect(r.x + cw - 6., r.y - 8., 18., 17.),
                13.,
                TEXT,
                Mono,
            );
        }
    }
    fn camp_markers(&self, p: &mut Pen) {
        let g = self.game();
        let unit = self.cam.unit(self.layout);
        let build = self.tab == Tab::Build;
        for (i, &spot) in g.camp.iter().enumerate() {
            if i == 0 && !build {
                continue;
            }
            let (x, y) = self.project(center(spot));
            if !self.layout.map.has((x, y)) {
                continue;
            }
            let w = if i == 0 {
                site_size(0) * unit
            } else {
                70. * unit
            };
            let area = rect(x - w / 2., y - w * 0.67, w, w);
            p.hit(area, Building(i));
            let hover = p.hover == Some(Building(i));
            let pick = build && i == self.building;
            if hover || pick {
                brackets(p, area.inset(-4.), if pick { GOLD } else { TEXT }, 10.);
            }
            if let Some(job) = g.jobs[0].filter(|j| j.item == i) {
                let bar = rect(x - 30., y - w * 0.7 - 7., 60., 5.);
                p.fill(bar.inset(-2.), DARK);
                p.bar(bar, job.progress(self.time()), MINT);
            }
            if hover || pick || build && self.cam.zoom >= 0.8 {
                let r = rect(x - 45., y + w * 0.30 + 3., 90., 23.);
                p.frame(
                    r,
                    if pick { GOLD } else { DARK },
                    if pick { TEXT } else { SKY },
                    3.,
                );
                p.hit(r, Building(i));
                p.left(
                    PROJECTS[i].name,
                    r.x + 6.,
                    r.y + 11.,
                    46.,
                    13.,
                    if pick { DARK } else { TEXT },
                    Strong,
                );
                p.right(
                    &format!("Lv.{}", g.levels[i]),
                    r.x + 84.,
                    r.y + 11.,
                    39.,
                    11.,
                    if pick { DARK } else { GOLD },
                    Mono,
                );
            }
        }
    }
    fn preview_lot(&self, p: &mut Pen) {
        let g = self.game();
        let scene = self.layout.map;
        p.hit(scene, Place);
        let target = cell(self.cam.world(self.layout, self.cursor));
        let unit = CELL * self.cam.unit(self.layout);
        for y in -12..=12 {
            for x in -12..=12 {
                let c = (CAMP[0].0 + x, CAMP[0].1 + y);
                if !g.terrain().place_ok(c, &g.camp, self.building) {
                    continue;
                }
                let (u, v) = self.project(center(c));
                p.wash(
                    rect(u - unit / 2. + 1., v - unit / 2. + 1., unit - 2., unit - 2.),
                    0x2bf2bb,
                    72,
                );
            }
        }
        if scene.has(self.cursor) {
            let (u, v) = self.project(center(target));
            let w = unit * 3.5;
            let valid = g.terrain().place_ok(target, &g.camp, self.building);
            let area = rect(u - w * 0.5, v - w * 0.67, w, w);
            p.image(area, &p.scene.buildings[self.building]);
            p.wash(area, if valid { MINT } else { RED }, 84);
            brackets(p, area, if valid { MINT } else { RED }, 10.);
        }
    }
    fn map_controls(&self, p: &mut Pen) {
        let l = self.layout;
        let m = l.map;
        let y = m.y + m.h;
        if self.tab == Tab::Build {
            p.button(
                rect(15., y - 61., 139., 46.),
                Open(Tab::Map),
                "‹   返回战区",
                Base,
                15.,
            );
            let r = rect(165., y - 61., 306., 45.);
            p.frame(r, DARK, LINE, 4.);
            p.center(
                if self.relocating {
                    "点绿色空地迁建  ·  右键取消"
                } else {
                    "选择建筑升级或迁建  ·  B 返回母港"
                },
                r,
                14.,
                TEXT,
                Strong,
            );
        } else if !self.cam.overview {
            self.field_strip(p);
        }
        let r = Camera::radar(l);
        if !self.cam.overview && self.radar_visible {
            p.frame(r.inset(-5.), DARK, LINE, 4.);
            p.image(r, &self.ground.radar);
            p.wash(r, INK, 88);
            for (i, hold) in self.game().places.iter().enumerate() {
                let col = if self.game().threat.is_some_and(|t| t.site == i) {
                    RED
                } else if i == self.plan.dest {
                    GOLD
                } else if hold.side == Side::Free {
                    0xefdeab
                } else {
                    side_color(hold.side)
                };
                let c = self.game().road(i).at();
                let x = r.x + c.0 * r.w / WIDTH;
                let y = r.y + c.1 * r.h / HEIGHT;
                let a = if i == HOME || i == FORT || i == self.plan.dest {
                    7.
                } else {
                    4.
                };
                p.fill(
                    rect(x - a / 2. - 1., y - a / 2. - 1., a + 2., a + 2.),
                    SHADOW,
                );
                p.fill(rect(x - a / 2., y - a / 2., a, a), col);
            }
            for march in self
                .game()
                .marches
                .iter()
                .filter(|m| !overseas(m.plan.dest))
            {
                let pos = self
                    .game()
                    .road(march.plan.dest)
                    .along(march.position(self.time()));
                p.fill(
                    rect(
                        r.x + pos.0 * r.w / WIDTH - 1.5,
                        r.y + pos.1 * r.h / HEIGHT - 1.5,
                        4.,
                        4.,
                    ),
                    0xffffff,
                );
            }
            if let Some((_, _, _, path)) = &self.incoming
                && let Some(t) = self.game().threat
            {
                let phase = 1.
                    - (t.due as f64 - self.time()) as f32
                        / if self.game().hard { 90. } else { 135. };
                let (x, y) = path.along(phase);
                p.frame(
                    rect(
                        r.x + x * r.w / WIDTH - 3.,
                        r.y + y * r.h / HEIGHT - 3.,
                        6.,
                        6.,
                    ),
                    RED,
                    TEXT,
                    1.,
                );
            }
            self.radar_units(p, r);
            let box_ = self.cam.footprint(l);
            for f in [
                rect(box_.x, box_.y, box_.w, 1.5),
                rect(box_.x, box_.y + box_.h - 1.5, box_.w, 1.5),
                rect(box_.x, box_.y, 1.5, box_.h),
                rect(box_.x + box_.w - 1.5, box_.y, 1.5, box_.h),
            ] {
                p.fill(f, 0xffffff);
            }
            p.hit(r.inset(-4.), Radar);
            p.button(
                rect(r.x + r.w - 29., r.y - 29., 32., 26.),
                ToggleRadar,
                "−",
                Quiet,
                15.,
            );
        }
        let pos = cell(self.cam.center);
        let readout = rect(14., m.y + 14., 161., 31.);
        p.frame(readout, DARK, LINE, 4.);
        p.center(
            &if self.cam.overview {
                "全图  ·  选择据点".into()
            } else {
                format!("X {:03}   Y {:03}", pos.0, pos.1)
            },
            readout,
            13.,
            TEXT,
            Mono,
        );
        p.button(
            rect(181., m.y + 14., 64., 32.),
            Jump(HOME),
            "回港",
            Quiet,
            13.,
        );
        p.button(
            rect(251., m.y + 14., 76., 32.),
            Overview,
            if self.cam.overview {
                "返回"
            } else {
                "全图  G"
            },
            if self.cam.overview { Gold } else { Quiet },
            13.,
        );
        if self.tab == Tab::Map {
            p.button(
                rect(m.w - 383., m.y + 14., 122., 33.),
                Open(Tab::Drills),
                "指挥演习  X",
                Base,
                13.,
            );
            p.button(
                rect(m.w - 251., m.y + 14., 122., 33.),
                Open(Tab::Atlas),
                "世界地图  Z",
                Active,
                13.,
            );
        }
        if self.cam.overview {
            return;
        }
        if self.tab == Tab::Map {
            p.button(
                rect(m.w - 119., m.y + 14., 102., 33.),
                FindEnemy,
                "搜敌   F",
                Danger,
                14.,
            );
        }
        if !self.radar_visible {
            p.button(
                rect(m.w - 97., y - 91., 83., 33.),
                ToggleRadar,
                "小地图",
                Quiet,
                13.,
            );
        }
        for (i, (action, label, width)) in [
            (Labels, if self.labels { "标记" } else { "显示" }, 51.),
            (Zoom(-1), "−", 31.),
            (ResetMap, &*format!("{:.0}%", self.cam.zoom * 100.), 59.),
            (Zoom(1), "+", 31.),
            (Target, "◎", 35.),
        ]
        .into_iter()
        .enumerate()
        {
            let x = m.w - 240. + [0., 56., 92., 156., 192.][i];
            p.button(
                rect(x, y - 53., width, 36.),
                action,
                label,
                if i == 0 && self.labels { Active } else { Quiet },
                if i < 3 && i != 1 { 13. } else { 18. },
            );
        }
    }
}
fn site_size(i: usize) -> f32 {
    match i {
        HOME => 106.,
        FORT => 115.,
        6 | 5 | 10 => 92.,
        11 => 79.,
        _ => 75.,
    }
}
