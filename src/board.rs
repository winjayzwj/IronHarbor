use crate::{
    draw::*,
    ui::{Action, Harbor, NAV, Tab},
};
use Action::*;
use Button::*;
use Face::*;
use iron_harbor::{
    sea::{overseas, place_name},
    world::*,
};

impl Harbor {
    pub fn paint(&self, p: &mut Pen) {
        let l = self.layout;
        p.fill(rect(0., 0., l.w, l.h), DARK);
        if self.tab == Tab::Combat {
            self.draw_battle(p);
        } else {
            if overseas(self.plan.dest) {
                p.clip(l.map, |p| self.atlas(p));
            } else {
                p.clip(l.map, |p| self.terrain(p));
            }
            if self.field_panel_active() {
                self.command_panel(p);
            } else if self.tab == Tab::Build {
                self.base_view(p);
            } else {
                self.sidebar(p);
            }
            self.header(p);
            self.dock(p);
            if !matches!(self.tab, Tab::Map | Tab::Build | Tab::Atlas) {
                p.hits.clear();
                self.dialog(p);
            }
        }
        if self.war().defeated && self.tab == Tab::Map {
            self.overrun(p);
            return;
        }
        if let Some(k) = self.keyboard
            && let Some(h) = p.hits.iter().rev().find(|h| h.action == k)
        {
            brackets(p, h.area.inset(-3.), GOLD, 7.);
        }
        if let Some((text, _)) = &self.toast {
            let w = (text.chars().count() as f32 * 14. + 46.).clamp(180., 545.);
            let x = if matches!(self.tab, Tab::Map | Tab::Build | Tab::Atlas) {
                l.map.w * 0.5
            } else {
                l.w * 0.5
            };
            let r = rect(
                x - w / 2.,
                if matches!(self.tab, Tab::Map | Tab::Build | Tab::Atlas) {
                    l.top + 63.
                } else if self.tab == Tab::Combat {
                    l.h - 279.
                } else {
                    l.h - 59.
                },
                w,
                38.,
            );
            p.frame(r, INK, ACCENT, 4.);
            p.center(text, r, 14., TEXT, Strong);
        }
        if let Some(reason) = &self.save_error {
            let r = rect(l.map.w * 0.5 - 240., l.top + 57., 480., 34.);
            p.frame(r, 0x622c26, RED, 3.);
            p.center(
                &format!("未保存 · {reason}"),
                r.inset(4.),
                13.,
                TEXT,
                Strong,
            );
        }
    }

    fn header(&self, p: &mut Pen) {
        let l = self.layout;
        let g = self.game();
        let h = l.top;
        let left = (84. / l.scale).max(72.);
        p.fill(rect(0., 0., l.w, h), PANEL);
        p.fill(rect(0., 0., l.w, 2.), LINE);
        p.fill(rect(0., h - 4., l.w, 4.), INK);
        p.fill(rect(0., h - 3., l.w, 1.), 0x51727a);
        p.image(rect(left, 10., 46., 46.), &p.art.lighthouse);
        p.left("铁湾远征", left + 54., 25., 134., 24., TEXT, Title);
        p.left("IRON HARBOR", left + 55., 48., 130., 11.5, GOLD, Mono);
        let controls = l.w - 327.;
        let start = left + 186.;
        let stride = (controls - start) / 4.;
        for (i, rate) in g.income().into_iter().enumerate() {
            let x = start + i as f32 * stride;
            let area = rect(x, 6., stride, 54.);
            p.hit(area, Open(Tab::Resources));
            if p.hover == Some(Open(Tab::Resources)) {
                p.fill(area.inset(2.), LITE);
            }
            p.fill(rect(x, 14., 1., 38.), LINE);
            let x = x + (stride - 120.).max(0.) / 2. + 8.;
            p.icon(i, x + 18., 33., 38.);
            let cap = g.stores[i] >= g.limit();
            p.left(
                &format!("{}", g.stores[i]),
                x + 45.,
                24.,
                91.,
                23.,
                if cap { GOLD } else { TEXT },
                Digits,
            );
            p.left(GOODS[i], x + 45., 47., 36., 12., SOFT, Strong);
            p.left(
                &if cap {
                    "满仓".into()
                } else {
                    format!("+{rate}/分")
                },
                x + 75.,
                47.,
                stride - 73.,
                11.5,
                if cap { GOLD } else { MINT },
                Strong,
            );
        }
        p.fill(rect(controls, 14., 1., 38.), LINE);
        let minutes = g.time + 8 * 60;
        let hour = (minutes / 60) % 24;
        let day = minutes / 1440 + 1;
        let x = controls + 18.;
        let night = !(6..19).contains(&hour);
        let c = if night { SKY } else { GOLD };
        p.fill(rect(x + 2., 28., 14., 12.), c);
        p.fill(rect(x + 4., 26., 10., 16.), c);
        if night {
            p.fill(rect(x + 7., 25., 11., 12.), PANEL);
        } else {
            for (a, b) in [
                (-2., 33.),
                (18., 33.),
                (8., 22.),
                (8., 44.),
                (0., 25.),
                (16., 25.),
                (0., 41.),
                (16., 41.),
            ] {
                p.fill(rect(x + a, b, 2., 2.), c);
            }
        }
        p.left(
            &format!("第 {day} 天"),
            x + 31.,
            21.,
            78.,
            12.,
            SOFT,
            Strong,
        );
        p.left(
            &format!("{hour:02}:{:02}", minutes % 60),
            x + 31.,
            43.,
            92.,
            17.,
            TEXT,
            Mono,
        );
        p.button(
            rect(l.w - 211., 15., 38., 39.),
            Pause,
            if self.book.paused { "▶" } else { "Ⅱ" },
            if self.book.paused { Gold } else { Base },
            16.,
        );
        p.button(
            rect(l.w - 166., 15., 54., 39.),
            Speed,
            &format!("{}×", SPEEDS[self.book.speed]),
            Base,
            16.,
        );
        p.button(
            rect(l.w - 99., 15., 37., 39.),
            Open(Tab::Help),
            "?",
            Quiet,
            18.,
        );
        p.button(
            rect(l.w - 55., 15., 38., 39.),
            Open(Tab::Settings),
            "⚙",
            Quiet,
            20.,
        );
    }

    fn dock(&self, p: &mut Pen) {
        let l = self.layout;
        let y = l.h - l.bottom;
        let g = self.game();
        p.fill(rect(0., y, l.w, l.bottom), DARK);
        p.fill(rect(0., y, l.w, 3.), INK);
        p.rule(0., y + 3., l.w);
        let stride = l.map.w / NAV.len() as f32;
        for (i, tab) in NAV.iter().copied().enumerate() {
            let x = i as f32 * stride;
            let r = rect(x, y + 4., stride, l.bottom - 4.);
            p.hit(r, Open(tab));
            let active = self.tab == tab || self.tab == Tab::Frontline && tab == Tab::Orders;
            if active || p.hover == Some(Open(tab)) {
                p.fill(r, if active { 0x34494a } else { LITE });
                p.fill(
                    rect(x, y + 3., stride, 3.),
                    if active { GOLD } else { SOFT },
                );
            }
            p.fill(rect(x, y + 13., 1., l.bottom - 22.), LINE);
            let mid = r.mid().0;
            if tab == Tab::Atlas {
                p.image(rect(mid - 51., y + 17., 36., 36.), &p.art.compass);
                if !active {
                    p.fill(rect(x + 4., y + 3., stride - 8., 2.), SKY);
                }
            } else {
                p.icon(ICONS[i], mid - 36., y + 35., 36.);
            }
            p.left(
                tab.title(),
                mid - 11.,
                y + 34.,
                85.,
                15.,
                if active {
                    GOLD
                } else if tab == Tab::Atlas {
                    SKY
                } else {
                    TEXT
                },
                Strong,
            );
            let job = match tab {
                Tab::Build => g.jobs[0],
                Tab::Tech => g.jobs[1],
                Tab::Army => g.jobs[2],
                _ => None,
            };
            if let Some(job) = job {
                p.bar(
                    rect(x + 9., y + l.bottom - 6., stride - 18., 4.),
                    job.progress(self.time()),
                    MINT,
                );
            }
            let value = match tab {
                Tab::Orders => g.marches.len() + usize::from(self.war().deployed() > 0),
                Tab::Mail => g.unread(),
                Tab::Atlas => g.marches.iter().filter(|m| overseas(m.plan.dest)).count(),
                _ => 0,
            };
            if value > 0 {
                let badge = rect(mid + 40., y + 7., 22., 17.);
                p.frame(
                    badge,
                    if tab == Tab::Mail { 0xa24b39 } else { 0x276c7f },
                    INK,
                    4.,
                );
                p.center(&value.to_string(), badge, 11.5, TEXT, Mono);
            }
        }
        let x = l.map.w;
        p.fill(rect(x, y, l.side, l.bottom), PANEL);
        p.fill(rect(x, y, 2., l.bottom), INK);
        p.rule(x + 2., y, l.side);
        let area = rect(x + 2., y + 2., l.side - 2., l.bottom - 2.);
        if let Some(b) = g.front.live.first() {
            p.fill(area, 0x58302d);
            p.hit(area, Watch(b.id));
            p.left(
                &format!("{} · {}", place_name(b.site), b.kind.name()),
                x + 19.,
                y + 20.,
                l.side - 102.,
                14.,
                TEXT,
                Strong,
            );
            p.left(
                &format!("第 {} 回合    ·    点击指挥", b.rounds.len() + 1),
                x + 19.,
                y + 43.,
                l.side - 102.,
                13.,
                GOLD,
                Strong,
            );
            p.icon(4, l.w - 41., y + 34., 40.);
        } else if self.war().red_count() > 0 || self.tab == Tab::Map {
            self.threat_button(p, area);
        } else if let Some(t) = g.threat {
            p.hit(area, Jump(t.site));
            p.fill(area, 0x542d2a);
            p.left("敌军反攻", x + 17., y + 21., 118., 13., RED, Strong);
            p.right(
                &duration(t.due - g.time),
                l.w - 18.,
                y + 21.,
                120.,
                14.,
                RED,
                Mono,
            );
            p.left(
                &format!(
                    "{}  ·  守备 {} / 对方 {}",
                    SITES[t.site].name,
                    g.defense(t.site),
                    t.power
                ),
                x + 17.,
                y + 44.,
                l.side - 33.,
                14.,
                TEXT,
                Strong,
            );
        } else if let Some(m) = g.marches.iter().min_by_key(|m| m.until) {
            p.hit(area, Open(Tab::Orders));
            p.icon(12, x + 29., y + 31., 35.);
            p.left(
                &format!("{}  ·  {}", place_name(m.plan.dest), m.phase()),
                x + 58.,
                y + 23.,
                l.side - 145.,
                14.,
                TEXT,
                Strong,
            );
            p.right(
                &duration(m.until - g.time),
                l.w - 19.,
                y + 23.,
                82.,
                14.,
                MINT,
                Mono,
            );
            p.bar(
                rect(x + 58., y + 42., l.side - 78., 6.),
                m.progress(self.time()),
                MINT,
            );
        } else if let Some(r) = g.reports.first() {
            p.hit(area, Open(Tab::Mail));
            p.left("最新电报", x + 19., y + 19., 100., 12., SOFT, Strong);
            p.right(&duration(r.at), l.w - 20., y + 19., 106., 12., MUTED, Mono);
            p.left(
                &r.title,
                x + 19.,
                y + 43.,
                l.side - 54.,
                14.,
                report_color(r.channel),
                Strong,
            );
            p.right("›", l.w - 19., y + 42., 18., 22., SOFT, Strong);
        }
    }

    pub fn mission(&self, p: &mut Pen) {
        let g = self.game();
        let m = self.layout.map;
        let base = m.y + m.h;
        let r = rect(15., base - 76., 326., 61.);
        p.frame(
            r,
            if p.hover == Some(Open(Tab::Campaign)) {
                LITE
            } else {
                DARK
            },
            if p.hover == Some(Open(Tab::Campaign)) {
                GOLD
            } else {
                LINE
            },
            4.,
        );
        p.hit(r, Open(Tab::Campaign));
        p.portrait(0, rect(r.x + 7., r.y + 7., 47., 47.), LINE);
        let stage = g.objective();
        let (title, desc) = if let Some(n) = stage {
            (
                format!("{} / 7   {}", n + 1, g.quests()[n].0),
                g.quests()[n].1,
            )
        } else {
            ("战役胜利".into(), "海湾已光复，查看战役记录")
        };
        p.left(&title, r.x + 66., r.y + 18., 218., 14., GOLD, Strong);
        p.left(desc, r.x + 66., r.y + 40., 244., 12.5, TEXT, Body);
        p.right("›", r.x + r.w - 10., r.y + 19., 20., 22., GOLD, Strong);
        if self.book.paused {
            let r = rect(m.w / 2. - 76., base - 53., 152., 38.);
            p.button(r, Pause, "Ⅱ   已暂停 · 继续", Gold, 14.);
        }
    }
}
pub fn brackets(p: &mut Pen, r: Rect, color: u32, len: f32) {
    for (sx, sy) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.)] {
        p.fill(
            rect(r.x + sx * (r.w - len), r.y + sy * (r.h - 3.), len, 3.),
            color,
        );
        p.fill(
            rect(r.x + sx * (r.w - 3.), r.y + sy * (r.h - len), 3., len),
            color,
        );
    }
}
