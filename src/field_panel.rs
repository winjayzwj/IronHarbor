//! Command deck and global threat indicator.
use crate::{
    command::{Aim, Control as C},
    draw::*,
    field_view::{CORAL, GREEN},
    ui::{Action::*, Harbor, Tab},
};
use Button::*;
use Face::*;
use iron_harbor::{
    combat::{HP, headcount},
    field::*,
    world::*,
};
const SKILLS: [(&str, &str); 4] = [
    ("领航", "伤害 +40%"),
    ("协防", "承伤 −40%"),
    ("整修", "幸存者回复"),
    ("干扰", "延缓敌方行动"),
];
impl Harbor {
    pub fn command_panel(&self, p: &mut Pen) {
        let l = self.layout;
        let g = self.game();
        let w = self.war();
        let map = l.map;
        let x = map.w;
        p.fill(rect(x, l.top, l.side, map.h), PANEL);
        p.fill(rect(x, l.top, 3., map.h), INK);
        let a = x + 15.;
        let width = l.side - 29.;
        let end = a + width;
        let hero = (map.h - 529.).clamp(100., 173.);
        let r = rect(x + 3., l.top, l.side - 3., hero);
        let tw = r.w.max(hero * 2.);
        p.clip(r, |p| {
            p.image(
                rect(r.mid().0 - tw / 2., r.mid().1 - tw / 4., tw, tw * 0.5),
                &p.art.frontline,
            );
            for i in 0..15 {
                p.wash(
                    rect(r.x, r.y + hero - 75. + i as f32 * 5., r.w, 5.),
                    SHADOW,
                    15 * i + 10,
                );
            }
        });
        let t = rect(a, l.top + 10., 97., 24.);
        let hot = w.hot() || w.attacking();
        p.frame(t, INK, if hot { CORAL } else { SKY }, 3.);
        let state = if w.defeated {
            "失守"
        } else if self.book.paused {
            "暂停"
        } else if hot {
            "交战"
        } else {
            "战备"
        };
        p.center(
            &format!("前线  /  {state}"),
            t,
            12.,
            if hot { RED } else { TEXT },
            Strong,
        );
        p.button(
            rect(end - 76., l.top + 8., 76., 29.),
            Open(Tab::Campaign),
            "战役  ›",
            Quiet,
            12.5,
        );
        let cap = War::hq_cap(g);
        let hp = w.gate(g);
        let col = if hp * 2 < cap { RED } else { GREEN };
        let mut y = l.top + hero;
        p.left("铁湾司令部", a, y - 29., 160., 21., TEXT, Strong);
        p.right(
            &format!("{} / {}", hp.div_ceil(100), cap / 100),
            end,
            y - 27.,
            138.,
            14.,
            col,
            Mono,
        );
        p.bar(
            rect(x + 3., y - 6., l.side - 3., 6.),
            hp as f32 / cap as f32,
            col,
        );
        let count = self.orders.pick.len();
        let mut numbers = [0u32; 3];
        let mut health = [0u32; 3];
        let mut cargo = 0;
        let mut first = None;
        let mut same = true;
        for u in &w.units {
            if u.red || count > 0 && !self.orders.chosen(u.id) {
                continue;
            }
            numbers[u.kind] += 1;
            health[u.kind] += u.hp;
            cargo += u.cargo();
            if first.is_some_and(|a| a != u.duty) {
                same = false;
            } else {
                first = Some(u.duty);
            }
        }
        y += 15.;
        let status = if count == 0 {
            format!("现役部队   {}", headcount(numbers))
        } else {
            format!(
                "选中   {count}  /  {}",
                if same {
                    first.map_or("待命", Duty::name)
                } else {
                    "混编"
                }
            )
        };
        p.left(&status, a, y + 12., width - 103., 16., TEXT, Strong);
        p.button(
            rect(end - 93., y - 1., 93., 28.),
            Direct(C::All),
            "全选   Q",
            if count != 0 && count == w.units.len() - w.red_count() {
                Active
            } else {
                Base
            },
            12.5,
        );
        let stride = (width + 6.) / 3.;
        for i in 0..3 {
            let row = rect(a + i as f32 * stride, y + 36., stride - 6., 76.);
            let action = Direct(C::Class(i));
            let hover = p.hover == Some(action);
            let active = count > 0 && numbers[i] > 0;
            p.frame(
                row,
                if hover { LITE } else { DARK },
                if active { SKY } else { LINE },
                3.,
            );
            let pic = if i == 2 {
                &p.art.field_fx[0]
            } else {
                &p.art.troops[i * 8]
            };
            p.image(rect(row.x + 3., row.y + 6., 36., 36.), pic);
            p.left(
                &numbers[i].to_string(),
                row.x + 43.,
                row.y + 25.,
                row.w - 44.,
                19.,
                if active { SKY } else { TEXT },
                Digits,
            );
            p.center(
                UNITS[i],
                rect(row.x, row.y + 42., row.w, 23.),
                13.,
                SOFT,
                Strong,
            );
            p.bar(
                rect(row.x + 7., row.y + 67., row.w - 14., 4.),
                health[i] as f32 / (numbers[i] * HP[i]).max(1) as f32,
                if active { SKY } else { MINT },
            );
            p.hit(row, action);
        }
        p.left(
            &if count == 0 {
                format!("出营 {}   ·   载货 {cargo}", w.deployed())
            } else {
                format!(
                    "总生命 {}   ·   载货 {cargo}",
                    headcount(health).div_ceil(100)
                )
            },
            a,
            y + 131.,
            width - 84.,
            12.5,
            SOFT,
            Body,
        );
        p.button(
            rect(end - 82., y + 118., 82., 27.),
            Direct(if count == 0 { C::Threat } else { C::Clear }),
            if count == 0 {
                "定位敌军"
            } else {
                "取消选择"
            },
            Quiet,
            12.,
        );
        y += 156.;
        let empty = count == 0;
        if empty {
            p.frame(rect(a, y, width, 91.), DARK, LINE, 3.);
            p.left(
                "左键框选  ·  右键下令",
                a + 13.,
                y + 18.,
                width - 20.,
                14.,
                GOLD,
                Strong,
            );
            p.left(
                "右键敌军追击，右键据点占领",
                a + 13.,
                y + 45.,
                width - 20.,
                13.,
                TEXT,
                Body,
            );
            p.left(
                "WASD 或中键拖动，滚轮缩放",
                a + 13.,
                y + 69.,
                width - 20.,
                13.,
                SOFT,
                Body,
            );
        } else {
            for (i, (name, cmd)) in [
                ("移动", C::Aim(Aim::Move)),
                ("推进  U", C::Aim(Aim::Advance)),
                ("停止  K", C::Stop),
                ("掠夺", C::Aim(Aim::Raid)),
                ("采集  I", C::Aim(Aim::Collect)),
                ("回营  J", C::Home),
            ]
            .into_iter()
            .enumerate()
            {
                let row = rect(
                    a + (i % 3) as f32 * stride,
                    y + (i / 3) as f32 * 48.,
                    stride - 6.,
                    42.,
                );
                let on = matches!(cmd,C::Aim(mode) if Some(mode)==self.orders.aim);
                p.button(
                    row,
                    Direct(cmd),
                    name,
                    if on {
                        Gold
                    } else if cmd == C::Home {
                        Active
                    } else {
                        Base
                    },
                    14.,
                );
            }
        }
        y += 102.;
        let slot = (width + 5.) / 4.;
        for k in 1..=4u8 {
            let n = w.units.iter().filter(|u| u.group == k).count();
            let selected = n > 0
                && n == count
                && w.units
                    .iter()
                    .filter(|u| u.group == k)
                    .all(|u| self.orders.chosen(u.id));
            let label = if n == 0 {
                format!("{k}  +")
            } else {
                format!("{k} · {n}")
            };
            p.button(
                rect(a + slot * f32::from(k - 1), y, slot - 5., 30.),
                Direct(C::Group(k)),
                &label,
                if selected { Active } else { Quiet },
                13.,
            );
        }
        p.left(
            "Shift + 数字编组",
            a,
            y + 49.,
            width - 124.,
            12.,
            SOFT,
            Body,
        );
        p.button(
            rect(end - 111., y + 36., 111., 28.),
            Direct(C::Track),
            if self.orders.tracking {
                "取消跟随  P"
            } else {
                "跟随部队  P"
            },
            if empty {
                Disabled
            } else if self.orders.tracking {
                Active
            } else {
                Quiet
            },
            12.,
        );
        let bottom = l.h - l.bottom;
        let line = (bottom - 177.).max(y + 78.);
        p.rule(a, line, width);
        let duration = w.seconds(w.buff_until);
        p.left(
            &format!("指挥值   {} / 100", w.focus),
            a,
            line + 22.,
            153.,
            14.,
            GOLD,
            Strong,
        );
        let tip = if duration > 0 {
            format!("{}  {} 秒", SKILLS[w.skill].0, duration)
        } else if let Some(Direct(C::Skill(k))) = p.hover {
            SKILLS[k].1.to_string()
        } else {
            "持续 8 秒".into()
        };
        p.right(&tip, end, line + 22., 145., 12., SOFT, Strong);
        p.bar(rect(a, line + 39., width, 5.), w.focus as f32 / 100., GOLD);
        for (i, (name, _)) in SKILLS.iter().enumerate() {
            let active = w.buff_until > w.step && w.skill == i;
            p.button(
                rect(a + slot * i as f32, line + 53., slot - 5., 35.),
                Direct(C::Skill(i)),
                name,
                if active {
                    Active
                } else if w.focus >= 100 && duration == 0 {
                    Gold
                } else {
                    Disabled
                },
                13.,
            );
        }
        p.left(
            &format!(
                "阵亡 {}    歼敌 {}    损车 {}",
                w.stats.lost[0] + w.stats.lost[1],
                w.stats.killed[0] + w.stats.killed[1],
                w.stats.lost[2]
            ),
            a,
            line + 108.,
            width - 80.,
            12.5,
            SOFT,
            Strong,
        );
        p.button(
            rect(end - 79., line + 95., 79., 26.),
            Open(Tab::Frontline),
            "态势  N",
            Quiet,
            12.5,
        );
        let cost = if w.next_repair > w.step {
            format!("整备中  {} 秒", w.seconds(w.next_repair))
        } else if w.hq_damage > 0 {
            "抢修  ·  木45 钢35".into()
        } else {
            "基地完好".into()
        };
        p.button(
            rect(a, bottom - 52., width * 0.57, 41.),
            Direct(C::Repair),
            &cost,
            if w.hq_damage > 0 && w.next_repair <= w.step && g.can_pay(REPAIR) {
                Gold
            } else {
                Disabled
            },
            13.5,
        );
        p.button(
            rect(a + width * 0.57 + 7., bottom - 52., width * 0.43 - 7., 41.),
            Open(Tab::Army),
            "整备部队",
            Base,
            14.,
        );
    }

    pub fn threat_button(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        let w = self.war();
        let (x, y) = (r.x + 13., r.y);
        let next = w.seconds(w.next_wave);
        let assault = w.attacking();
        let active = w.red_count() > 0;
        p.hit(r, Direct(if active { C::Threat } else { C::Deck }));
        p.fill(
            r,
            if assault {
                0x622d2b
            } else if active {
                0x402d2e
            } else {
                PANEL
            },
        );
        let icon = if active { 13 } else { 12 };
        p.image(rect(x, y + 12., 40., 40.), &p.art.field_fx[icon]);
        let title = if assault {
            format!("敌袭母港  ·  第 {} 波", w.wave)
        } else if let Some(enemy) = w.threat() {
            format!(
                "{}   /   敌军 {}",
                SITES[enemy.duty.site().unwrap_or(HOME)].name,
                w.red_count()
            )
        } else if g.owns(FORT) {
            "战区已平定".into()
        } else {
            format!("下一波   {}", duration(next))
        };
        let detail = if w.hq_hit > 0 && w.step.saturating_sub(w.hq_hit) < 40 {
            format!(
                "交火 {} 秒    ·    母港耐久 {}%",
                w.step.saturating_sub(w.attack_since) / HZ,
                100 * w.gate(g) / War::hq_cap(g)
            )
        } else if active {
            "点击定位敌军   Y".into()
        } else {
            format!(
                "母港耐久 {}%  ·  点击指挥",
                w.gate(g) * 100 / War::hq_cap(g)
            )
        };
        p.left(
            &title,
            x + 49.,
            y + 20.,
            r.w - 93.,
            14.,
            if active { RED } else { TEXT },
            Strong,
        );
        p.left(&detail, x + 49., y + 42., r.w - 68., 12., SOFT, Body);
        p.right("›", r.x + r.w - 16., y + 30., 18., 22., GOLD, Strong);
        p.bar(
            rect(r.x + 3., r.y + r.h - 5., r.w - 6., 4.),
            w.gate(g) as f32 / War::hq_cap(g) as f32,
            if assault { RED } else { MINT },
        );
    }
    pub fn overrun(&self, p: &mut Pen) {
        let l = self.layout;
        let w = self.war();
        let all = rect(0., 0., l.w, l.h);
        let x = l.w / 2. - 249.;
        let y = l.h / 2. - 189.;
        p.hits.clear();
        p.hit(all, Surface);
        p.wash(all, SHADOW, 180);
        let r = rect(x, y, 498., 378.);
        p.frame(r, PANEL, RED, 5.);
        let hero = rect(x + 2., y + 2., 494., 144.);
        p.clip(hero, |p| {
            p.image(rect(hero.x, hero.y - 50., 494., 247.), &p.art.frontline)
        });
        p.wash(hero, 0x42180f, 90);
        p.center("铁湾港失守", rect(x, y + 153., 498., 42.), 24., RED, Strong);
        p.center(
            &format!(
                "第 {} 波    ·    守住 {} 波    ·    累计失守 {} 次",
                w.wave, w.stats.repelled, w.stats.breaches
            ),
            rect(x, y + 203., 498., 27.),
            14.,
            GOLD,
            Strong,
        );
        p.center(
            "伤亡和已建成的设施保留，港区将恢复部分耐久。",
            rect(x, y + 236., 498., 28.),
            14.,
            TEXT,
            Body,
        );
        p.center(
            "重整后有 100 秒准备下一次防守。",
            rect(x, y + 262., 498., 29.),
            13.,
            SOFT,
            Body,
        );
        p.button(
            rect(x + 73., y + 307., 352., 49.),
            Direct(C::Rebuild),
            if cfg!(target_os = "windows") {
                "重整防线    Enter"
            } else {
                "重整防线    ↵"
            },
            Gold,
            17.,
        );
    }
}
impl Harbor {
    pub fn frontline_list(&self, p: &mut Pen, r: Rect) {
        let (x, y, width) = (r.x, r.y, r.w);
        let w = self.war();
        let g = self.game();
        let tint = if w.attacking() { RED } else { SKY };
        p.frame(rect(x, y, width, 59.), DARK, LINE, 4.);
        p.image(
            rect(x + 10., y + 7., 43., 43.),
            &p.art.field_fx[if w.attacking() { 13 } else { 12 }],
        );
        p.left(
            &format!(
                "铁湾港   {} / {}",
                w.gate(g).div_ceil(100),
                War::hq_cap(g) / 100
            ),
            x + 65.,
            y + 20.,
            218.,
            15.,
            TEXT,
            Strong,
        );
        p.bar(
            rect(x + 65., y + 38., 199., 6.),
            w.gate(g) as f32 / War::hq_cap(g) as f32,
            tint,
        );
        let headline = if g.owns(FORT) {
            "敌方已停止出兵".to_string()
        } else {
            format!(
                "敌方库存 {}   /   下次集结 {}",
                w.enemy_stock,
                duration(w.seconds(w.next_wave))
            )
        };
        p.left(&headline, x + 292., y + 28., 327., 14., SOFT, Body);
        p.button(
            rect(x + width - 171., y + 10., 157., 39.),
            Open(Tab::Orders),
            &format!("后勤队列  {}/{}", g.marches.len(), g.lanes()),
            Base,
            14.,
        );
        for (i, name) in [
            "母港驻防",
            "野外行动",
            "采集和返航",
            "进攻母港",
            "争夺据点",
            "敌军撤回",
        ]
        .into_iter()
        .enumerate()
        {
            let section = i as u8;
            let n = |u: &&Unit| crate::command::section_of(u) == section;
            let mut numbers = [0u32; 3];
            let mut hp = 0;
            let mut cap = 0;
            let mut haul = 0;
            let mut site = None;
            for unit in w.units.iter().filter(n) {
                numbers[unit.kind] += 1;
                hp += unit.hp;
                cap += HP[unit.kind];
                haul += unit.cargo();
                if site.is_none() {
                    site = unit.duty.site();
                }
            }
            let ally = i < 3;
            let color = if cap == 0 {
                MUTED
            } else if ally {
                SKY
            } else {
                RED
            };
            let t = y + 71. + 61. * i as f32;
            let row = rect(x, t, width, 55.);
            let action = Direct(C::Slice(section));
            p.frame(
                row,
                if p.hover == Some(action) {
                    LITE
                } else if ally {
                    0x142c37
                } else {
                    0x302c33
                },
                LINE,
                3.,
            );
            if cap > 0 {
                p.hit(row, action);
            }
            let k = if i == 2 {
                0
            } else if i == 5 {
                2
            } else if ally {
                12
            } else {
                13
            };
            p.image(rect(x + 12., t + 5., 43., 43.), &p.art.field_fx[k]);
            p.left(name, x + 68., t + 20., 133., 15., color, Strong);
            p.bar(
                rect(x + 68., t + 37., 130., 5.),
                hp as f32 / cap.max(1) as f32,
                color,
            );
            for j in 0..3 {
                let left = x + 226. + j as f32 * 94.;
                let icon = if j == 2 {
                    &p.art.field_fx[if ally { 0 } else { 2 }]
                } else {
                    &p.art.troops[j * 8 + if ally { 0 } else { 4 }]
                };
                p.image(rect(left, t + 9., 34., 34.), icon);
                p.left(
                    &numbers[j].to_string(),
                    left + 37.,
                    t + 26.,
                    48.,
                    15.,
                    if numbers[j] > 0 { TEXT } else { MUTED },
                    Mono,
                );
            }
            let item = if haul > 0 {
                format!("货物  {haul}")
            } else if cap == 0 {
                "—".into()
            } else if let Some(s) = site {
                SITES[s].name.into()
            } else {
                format!("生命  {}%", hp * 100 / cap)
            };
            p.left(&item, x + 513., t + 26., 158., 14., SOFT, Strong);
            p.button(
                rect(x + width - 123., t + 9., 109., 36.),
                action,
                if ally { "选中定位" } else { "查看位置" },
                if cap == 0 {
                    Disabled
                } else if ally {
                    Base
                } else {
                    Danger
                },
                13.,
            );
        }
        p.rule(x, y + 444., width);
        let s = &w.stats;
        p.left(
            &format!(
                "累计击退 {} 波     占领 {} 次     掠夺 {} 次     失守 {} 次",
                s.repelled, s.flags, s.raids, s.breaches
            ),
            x,
            y + 464.,
            width,
            14.,
            GOLD,
            Strong,
        );
        p.left(
            &format!(
                "仓库被劫 {}   ·   战地回收 {}   ·   敌方运回 {}   ·   散落补给 {} 处",
                s.taken,
                s.recovered,
                s.income,
                w.drops.len()
            ),
            x,
            y + 493.,
            width,
            13.,
            SOFT,
            Body,
        );
    }
}
