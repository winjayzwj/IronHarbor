use crate::{
    draw::*,
    ui::{Action, Harbor, Tab},
};
use Action::*;
use Button::*;
use Face::*;
use iron_harbor::combat::{ADVERSARIES, ResultKind};
use iron_harbor::{
    game::*,
    sea::{PORTS, activity, overseas},
    world::*,
};

impl Harbor {
    pub fn sidebar(&self, p: &mut Pen) {
        let l = self.layout;
        let g = self.game();
        let dest = self.plan.dest;
        let sea = overseas(dest);
        let site = &SITES[if sea { HOME } else { dest }];
        let side = l.side;
        let h = l.map.h;
        let x = l.map.w;
        let y = l.top;
        let w = side - 36.;
        let a = x + 18.;
        let end = a + w;
        p.fill(rect(x, y, side, h), PANEL);
        p.fill(rect(x, y, 3., h), INK);
        p.fill(rect(x + 3., y, 1., h), LINE);
        let hero = (h - 501.).clamp(120., 172.);
        let picture = rect(x + 4., y, side - 4., hero);
        if sea {
            self.port_card(p, dest - COUNT, picture);
        } else {
            p.card(site.card, picture);
        }
        for i in 0..14 {
            p.wash(
                rect(x + 4., y + hero - 70. + 5. * i as f32, side, 5.),
                INK,
                (15 * i + 43) as u8,
            );
        }
        if sea {
            self.port_heading(p, picture, dest - COUNT);
        } else {
            let side_color = side_color(g.places[dest].side);
            let badge = rect(a, y + 12., 66., 24.);
            p.frame(badge, DARK, side_color, 3.);
            p.center(
                &format!(
                    "{} {}",
                    g.places[dest].side.name(),
                    if dest == HOME {
                        "HQ".into()
                    } else {
                        format!("L{}", site.tier)
                    }
                ),
                badge,
                12.,
                side_color,
                Strong,
            );
            p.left(site.name, a, y + hero - 26., 172., 23., TEXT, Strong);
            let pos = g.terrain().spots[dest];
            p.right(
                &format!("X{:03}  Y{:03}", pos.0, pos.1),
                end,
                y + hero - 22.,
                141.,
                12.,
                TEXT,
                Mono,
            );
        }
        let y = y + hero;
        p.fill(rect(x + 4., y - 2., side - 4., 2.), 0xb99253);
        if dest == HOME {
            self.home(p, a, y, w, h - hero);
            return;
        }
        if sea {
            let i = dest - COUNT;
            if let Some(locked) = g.ocean.locked_by(i) {
                self.locked_port(p, rect(a, y + 14., w, h - hero - 28.), i, locked);
                return;
            }
            if let Some(m) = g.dock_holds(i)
                && g.live_at(dest).is_none()
            {
                self.at_sea(p, m, rect(a, y + 15., w, h - hero - 30.));
                return;
            }
        } else {
            p.button(
                rect(end - 75., picture.y + 10., 75., 29.),
                Open(Tab::Intel),
                "情报  ›",
                Quiet,
                13.,
            );
        }
        if let Some(b) = g.live_at(dest) {
            let r = rect(a, y + 20., w, 54.);
            p.button(r, Watch(b.id), "进入战场   ›", Gold, 16.);
            for (i, f) in b.line.iter().enumerate() {
                let row = y + 105. + i as f32 * 114.;
                let label = if i == 0 {
                    "我军"
                } else {
                    ADVERSARIES[b.rival]
                };
                let dead = f.dead();
                p.left(label, a, row, 130., 17., TEXT, Strong);
                p.right(
                    &format!("士气 {}", f.morale),
                    end,
                    row,
                    124.,
                    15.,
                    GOLD,
                    Strong,
                );
                p.bar(
                    rect(a, row + 24., w, 9.),
                    f.remaining_bp() as f32 / 10000.,
                    if i == 0 { SKY } else { RED },
                );
                p.left(
                    &format!("阵亡 {}    车辆损毁 {}", dead[0] + dead[1], dead[2]),
                    a,
                    row + 58.,
                    w,
                    14.,
                    SOFT,
                    Strong,
                );
            }
            p.left("其他队伍", a, y + 341., w, 16., TEXT, Strong);
            p.button(
                rect(a, y + 369., w, 43.),
                Open(Tab::Orders),
                "查看行军队列",
                Base,
                14.,
            );
            return;
        }
        if let Some(m) = g.marches.iter().find(|m| m.plan.dest == dest) {
            let row = rect(a, y + 12., w, 37.);
            p.frame(row, DARK, LINE, 4.);
            p.center(
                &format!(
                    "{}任务   /   {}号队",
                    m.plan.order.name(),
                    m.plan.officer + 1
                ),
                row,
                14.,
                GOLD,
                Strong,
            );
            self.in_field(p, m, rect(a, y + 60., w, h - hero - 75.));
            return;
        }
        let orders = g.orders(dest);
        let stride = (w + 5.) / orders.len() as f32;
        for (j, order) in orders.iter().enumerate() {
            let r = rect(a + stride * j as f32, y + 12., stride - 5., 35.);
            p.button(
                r,
                Mode(*order),
                activity(Plan {
                    order: *order,
                    ..self.plan
                }),
                if *order == self.plan.order {
                    Active
                } else {
                    Quiet
                },
                14.,
            );
        }

        let q = g.quote(self.plan);
        let realtime = g.land_plan(self.plan);
        let sim = (self.plan.order.battle() && !realtime).then(|| g.forecast(self.plan));
        let danger = sim
            .as_ref()
            .is_some_and(|b| b.outcome != Some(ResultKind::Win))
            || realtime && q.power < q.defense;
        let cy = y + 62.;
        let officer = self.plan.officer;
        let r = rect(a, cy - 2., w, 58.);
        p.frame(
            r,
            if p.hover == Some(Open(Tab::Officers)) {
                LITE
            } else {
                DARK
            },
            LINE,
            4.,
        );
        p.hit(r, Open(Tab::Officers));
        p.portrait(officer, rect(a + 7., cy + 5., 44., 44.), LINE);
        p.left(OFFICERS[officer], a + 62., cy + 15., 75., 15., TEXT, Strong);
        p.left(
            &format!("Lv.{}", g.rank(officer)),
            a + 119.,
            cy + 15.,
            70.,
            12.,
            GOLD,
            Mono,
        );
        p.left(
            if g.front.recovery[officer] > g.time {
                "正在休整"
            } else if g.free(officer) {
                TRAITS[officer]
            } else {
                "正在执行任务"
            },
            a + 62.,
            cy + 36.,
            157.,
            12.5,
            if g.free(officer) { MINT } else { RED },
            Body,
        );
        p.right("换将  ›", end - 12., cy + 26., 84., 14., SOFT, Strong);
        p.left(
            if sea { "远航编队" } else { "出征编队" },
            a,
            cy + 77.,
            98.,
            15.,
            TEXT,
            Strong,
        );
        p.right(
            &if sea && self.plan.order == Order::Gather {
                format!("载重 {}", q.load)
            } else {
                format!("战力 {}", q.power)
            },
            end - 81.,
            cy + 77.,
            126.,
            13.,
            GOLD,
            Strong,
        );
        p.button(
            rect(end - 69., cy + 63., 69., 29.),
            Auto,
            "推荐",
            Quiet,
            13.,
        );
        for i in 0..3 {
            let row = cy + 114. + i as f32 * 40.;
            let max = g.stationed[i];
            let n = self.plan.crew[i];
            p.icon(4 + i, a + 15., row, 31.);
            p.left(UNITS[i], a + 37., row, 46., 14., TEXT, Strong);
            let m = rect(a + 81., row - 15., 58., 30.);
            p.hit(m, MaxUnit(i));
            p.center(
                &format!("共 {max}"),
                m,
                12.,
                if p.hover == Some(MaxUnit(i)) {
                    GOLD
                } else {
                    SOFT
                },
                Body,
            );
            p.button(
                rect(end - 131., row - 15., 33., 32.),
                Adjust(i, -1),
                "−",
                if n > 0 { Base } else { Disabled },
                18.,
            );
            p.center(
                &format!("{n}"),
                rect(end - 96., row - 15., 61., 30.),
                17.,
                if n == 0 { MUTED } else { TEXT },
                Mono,
            );
            p.button(
                rect(end - 33., row - 15., 33., 32.),
                Adjust(i, 1),
                "+",
                if n < max { Base } else { Disabled },
                17.,
            );
        }
        p.rule(a, cy + 217., w);
        let base = l.h - l.bottom - 14.;
        let v = cy + 229.;
        if self.plan.order == Order::Gather {
            let stride = (w + 6.) / 3.;
            for (j, name) in GATHER_NAMES.iter().enumerate() {
                let r = rect(a + stride * j as f32, v, stride - 6., 30.);
                p.button(
                    r,
                    Span(j),
                    &if sea {
                        ["轻载", "半舱", "满舱"][j].to_string()
                    } else {
                        format!("{} {}", name, ["30秒", "3分", "30分"][j])
                    },
                    if self.plan.span == j { Active } else { Quiet },
                    12.5,
                );
            }
        } else {
            let (label, info, col) = match self.plan.order {
                Order::Relief => (
                    "车队载重",
                    format!("{}  /  380", q.load),
                    if q.load >= 380 { MINT } else { RED },
                ),
                Order::Guard => (
                    "增援后守备",
                    format!(
                        "{} → {}",
                        q.defense,
                        q.defense + q.power.min(240 - g.places[dest].guard)
                    ),
                    MINT,
                ),
                Order::Survey => ("侦察效果", "守备 −20%   7 分钟".into(), SKY),
                _ => (
                    ADVERSARIES[g.enemy_leader(dest)],
                    format!("我 {}   /   敌 {}", q.power, q.defense),
                    if danger { RED } else { MINT },
                ),
            };
            p.left(label, a, v + 14., 133., 13., SOFT, Strong);
            p.right(&info, end, v + 14., 168., 14., col, Strong);
        }
        let row = base - 139.;
        let (label, value, col) = match self.plan.order {
            Order::Gather if sea => {
                let k = PORTS[dest - COUNT].specialty;
                ("预计运回", format!("{} +{}", GOODS[k], q.haul[k]), MINT)
            }
            Order::Claim if sea => {
                let port = PORTS[dest - COUNT];
                (
                    "通航产出",
                    format!("{} +{} / 分", GOODS[port.specialty], port.rate),
                    MINT,
                )
            }
            Order::Gather => (
                "预计采集",
                format!("{}  +{}", GOODS[site.resource], q.haul[site.resource]),
                MINT,
            ),
            Order::Claim => (
                "占领产出",
                format!(
                    "{} +{} / 分",
                    GOODS[site.resource], site.rate[site.resource]
                ),
                MINT,
            ),
            Order::Raid => (
                "掠夺上限",
                format!("总计 {} 单位", q.haul.iter().sum::<u32>()),
                MINT,
            ),
            Order::Guard => (
                "当前威胁",
                if let Some(t) = g.threat.filter(|t| t.site == dest) {
                    format!("{} 战力 · {}", t.power, duration(t.due - g.time))
                } else {
                    "暂无反攻".into()
                },
                SKY,
            ),
            Order::Relief => ("卸货后", "恢复全部产量".into(), MINT),
            Order::Survey => ("侦察目标", format!("守备  {}", q.defense), SKY),
        };
        p.left(label, a, row, 122., 13., SOFT, Body);
        p.right(&value, end, row, 192., 14., col, Strong);
        p.left(
            if sea {
                "货物与补给"
            } else {
                "出征消耗"
            },
            a,
            row + 26.,
            110.,
            13.,
            SOFT,
            Body,
        );
        let space = if sea || self.plan.order == Order::Relief {
            193.
        } else {
            126.
        };
        p.costs(q.cost, g.stores, end - space, row + 26., space);
        p.left(
            if realtime {
                "指挥方式"
            } else if sim.is_some() {
                "预计往返上限"
            } else {
                "往返总时长"
            },
            a,
            row + 52.,
            128.,
            13.,
            SOFT,
            Body,
        );
        p.right(
            &if realtime {
                "大地图实时作战".to_string()
            } else {
                duration(q.round_trip())
            },
            end,
            row + 52.,
            151.,
            15.,
            TEXT,
            Mono,
        );
        let check = g.check(self.plan);
        let info = if let Err(e) = check {
            e.to_string()
        } else if realtime {
            if danger {
                "我方战力偏低，可途中增援".to_string()
            } else {
                "可随时框选改道，伤亡永久生效".to_string()
            }
        } else if let Some(b) = sim.as_ref() {
            let [a, c, v] = b.line[0].dead();
            format!(
                "自动推演{}   ·   阵亡 {} 人  损车 {} 辆",
                if danger { "战败" } else { "胜利" },
                a + c,
                v
            )
        } else if sea && self.plan.order == Order::Gather {
            let k = PORTS[dest - COUNT].specialty;
            format!(
                "{}   ·   {} +{} / 分",
                if g.ocean.ports[dest - COUNT].joined {
                    "抵港后换货"
                } else {
                    "首航赠 3 枚航印"
                },
                GOODS[k],
                PORTS[dest - COUNT].rate
            )
        } else if self.plan.order == Order::Guard
            && g.threat
                .is_some_and(|t| t.site == dest && t.due < g.time + (q.travel + q.work) as u64)
        {
            "增援可能赶不上反攻".into()
        } else if self.plan.order == Order::Gather && self.plan.span > 0 {
            format!(
                "分批转运 × {} · 回港统一结算",
                if self.plan.span == 1 { 2 } else { 5 }
            )
        } else {
            format!("单程 {} 秒   /   作业 {} 秒", q.travel, q.work)
        };
        p.center(
            &info,
            rect(a, base - 79., w, 23.),
            12.5,
            if check.is_err() || danger { RED } else { SOFT },
            Body,
        );
        let text = match self.plan.order {
            Order::Gather if sea => "派船通商",
            Order::Survey if sea => "派遣侦航",
            Order::Claim if sea => "出航夺港",
            Order::Gather => "派遣采集",
            Order::Claim => "出营占领",
            Order::Raid => "出营掠夺",
            Order::Guard => "派遣增援",
            Order::Survey => "派遣侦察",
            Order::Relief => "运送救援物资",
        };
        let r = rect(a, base - 51., w, 51.);
        p.button(
            r,
            Send,
            text,
            if check.is_err() {
                Disabled
            } else if danger {
                Danger
            } else {
                Gold
            },
            17.,
        );
        p.right(
            "↵",
            end - 17.,
            base - 28.,
            35.,
            17.,
            if check.is_err() { MUTED } else { 0x6c411d },
            Strong,
        );
    }
    fn in_field(&self, p: &mut Pen, m: &March, r: Rect) {
        let g = self.game();
        let officer = m.plan.officer;
        let (x, y, w) = (r.x, r.y, r.w);
        p.card(9, rect(x, y, w, 103.));
        p.portrait(officer, rect(x + 12., y + 70., 58., 58.), GOLD);
        p.left(
            &format!("{}   /   {}", OFFICERS[officer], m.plan.order.name()),
            x + 84.,
            y + 120.,
            w - 87.,
            15.,
            TEXT,
            Strong,
        );
        let cy = y + 160.;
        p.left(m.phase(), x, cy, 125., 18., GOLD, Strong);
        p.right(
            &duration(m.until - g.time),
            x + w,
            cy,
            146.,
            19.,
            TEXT,
            Mono,
        );
        p.bar(rect(x, cy + 23., w, 9.), m.progress(self.time()), MINT);
        p.left("回港倒计时", x, cy + 55., 135., 14., SOFT, Strong);
        p.right(
            &duration(m.eta() - g.time),
            x + w,
            cy + 55.,
            141.,
            16.,
            TEXT,
            Mono,
        );
        for (i, n) in m.plan.crew.iter().enumerate() {
            let a = x + i as f32 * w / 3.;
            p.icon(4 + i, a + 14., cy + 98., 32.);
            p.left(&format!("× {n}"), a + 38., cy + 98., 65., 14., TEXT, Mono);
        }
        p.center(
            "返程到港后结算物资与人员",
            rect(x, y + r.h - 120., w, 25.),
            13.,
            SOFT,
            Body,
        );
        if m.leg == Leg::Back {
            p.center(
                &if m.carried == [0; 4] {
                    "执行完毕，正在回港".to_string()
                } else {
                    cargo_text(m.carried)
                },
                rect(x, y + r.h - 90., w, 38.),
                13.,
                MINT,
                Strong,
            );
        } else {
            p.button(
                rect(x, y + r.h - 90., w, 38.),
                Recall(m.id),
                "提前召回",
                Base,
                14.,
            );
        }
        p.button(
            rect(x, y + r.h - 46., w, 46.),
            Open(Tab::Orders),
            "查看行军队列",
            Gold,
            16.,
        );
    }
    fn home(&self, p: &mut Pen, x: f32, y: f32, w: f32, h: f32) {
        let g = self.game();
        p.left(
            &format!("司令部   Lv.{}", g.levels[0]),
            x,
            y + 30.,
            166.,
            19.,
            GOLD,
            Strong,
        );
        p.right(
            &format!("控制 {}/31 据点", g.control()),
            x + w,
            y + 30.,
            142.,
            13.,
            SKY,
            Strong,
        );
        p.left("港口驻军", x, y + 72., 142., 14., TEXT, Strong);
        p.right(
            &format!("编制 {} / {}", g.enlisted(), g.bunks()),
            x + w,
            y + 72.,
            160.,
            13.,
            SOFT,
            Strong,
        );
        for (i, n) in g.stationed.iter().enumerate() {
            let a = x + i as f32 * w / 3.;
            p.icon(4 + i, a + 18., y + 108., 34.);
            p.left(&n.to_string(), a + 42., y + 108., 53., 17., TEXT, Mono);
        }
        p.rule(x, y + 140., w);
        for (i, name) in ["建设", "研究", "整备"].iter().enumerate() {
            let cy = y + 173. + i as f32 * 68.;
            let t = [Tab::Build, Tab::Tech, Tab::Army][i];
            p.hit(rect(x, cy - 23., w, 62.), Open(t));
            p.left(name, x, cy, 50., 14., SOFT, Strong);
            if let Some(j) = g.jobs[i] {
                let label = if i == 2 {
                    UNITS[j.item]
                } else {
                    PROJECTS[j.item].name
                };
                p.left(label, x + 61., cy, w - 150., 15., TEXT, Strong);
                p.right(&duration(j.end - g.time), x + w, cy, 92., 14., MINT, Mono);
                p.bar(rect(x, cy + 20., w, 5.), j.progress(self.time()), MINT);
            } else {
                p.right(
                    "空闲   ›",
                    x + w,
                    cy,
                    95.,
                    14.,
                    if p.hover == Some(Open(t)) { GOLD } else { SOFT },
                    Strong,
                );
                p.rule(x, cy + 27., w);
            }
        }
        p.button(
            rect(x, y + h - 130., w, 40.),
            Open(Tab::Resources),
            "港口仓库",
            Base,
            15.,
        );
        p.button(
            rect(x, y + h - 78., w, 51.),
            Open(Tab::Build),
            "进入基地建设",
            Gold,
            17.,
        );
    }
}
