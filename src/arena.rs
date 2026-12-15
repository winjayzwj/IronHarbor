//! The battle stage is an observer of the simulator. Replays never call Game::advance.
use crate::{
    draw::*,
    ui::{Action::*, Harbor, Tab},
};
use Button::*;
use Face::*;
use iron_harbor::{
    combat::*,
    sea::{overseas, place_name},
    world::*,
};
use std::time::Instant;

#[derive(Default)]
pub struct Arena {
    pub id: u64,
    pub drill: Option<iron_harbor::drill::Drill>,
    pub step_to: Option<u64>,
    pub replay: Option<Instant>,
    pub step: Option<usize>,
    pub ledger: bool,
    pub fast: bool,
    pub confirm_exit: bool,
    pub last_hit: Option<Instant>,
    pub victory: bool,
    pub from_mail: bool,
}
impl Arena {
    pub fn shown_round(&self, count: usize) -> usize {
        self.step
            .or_else(|| self.replay.map(|t| t.elapsed().as_secs() as usize))
            .unwrap_or(count)
            .min(count)
    }
    pub fn replay_tick(&mut self) {
        if self
            .replay
            .is_some_and(|t| t.elapsed().as_secs_f32() > (MAX_ROUNDS + 2) as f32)
        {
            self.replay = None;
        }
    }
}
fn half_hit(p: &mut Pen, r: Rect, chosen: bool) {
    if chosen {
        p.fill(rect(r.x + 4., r.y + r.h - 3., r.w - 8., 2.), GOLD);
    }
}
fn round_tag(r: &Round, officer: usize) -> String {
    let mut suffix = String::new();
    if r.special {
        suffix = format!("   ·   {}", SIGNATURES[officer].0);
        if headcount(r.restored) > 0 {
            suffix.push_str(&format!(" +{}", hp_text(headcount(r.restored))));
        }
    }
    if r.rallied {
        suffix.push_str("   ·   鼓舞");
    }
    suffix
}
fn hp_text(v: u32) -> String {
    format!("{}.{:02}", v / 100, v % 100)
}
impl Harbor {
    pub fn fight(&self) -> Option<&Battle> {
        if self.tab == Tab::Combat {
            self.arena
                .drill
                .as_ref()
                .map(|d| &d.battle)
                .or_else(|| self.game().front.get(self.arena.id))
        } else {
            None
        }
    }
    pub fn watch(&mut self, id: u64) {
        let Some(b) = self.game().front.get(id) else {
            return;
        };
        let from_mail = self.tab == Tab::Mail;
        let old_win = self.arena.victory && self.tab == Tab::Combat;
        let replay = (from_mail && b.outcome.is_some() && !b.rounds.is_empty()).then(Instant::now);
        self.arena = Arena {
            id,
            from_mail,
            replay,
            victory: old_win,
            ..Default::default()
        };
        self.open(Tab::Combat);
    }
    pub fn leave_battle(&mut self) {
        if self.arena.drill.is_some() {
            self.open(Tab::Drills);
        } else if self.arena.victory {
            self.book.paused = true;
            self.open(Tab::Victory);
        } else {
            self.open(if self.arena.from_mail {
                Tab::Mail
            } else {
                self.area_tab()
            });
        }
        self.arena = Arena::default();
    }
    pub fn battle_paused(&self) -> bool {
        self.arena
            .drill
            .as_ref()
            .map_or(self.book.paused, |d| d.paused)
    }
    pub fn battle_clock(&self) -> f64 {
        self.arena
            .drill
            .as_ref()
            .map_or_else(|| self.time(), |d| d.seconds)
    }
    pub fn round_sound(&self) -> usize {
        self.fight().and_then(|b| b.rounds.last()).map_or(6, |r| {
            if r.special {
                9
            } else if r.orders[0].beats(r.orders[1]) {
                10
            } else if headcount(r.fallen[0]) + headcount(r.fallen[1]) > 0 {
                11
            } else {
                6
            }
        })
    }
    pub fn arena_animating(&self) -> bool {
        self.fight().is_some_and(|b| {
            self.arena
                .replay
                .is_some_and(|t| t.elapsed().as_secs_f32() < b.rounds.len() as f32 + 1.)
                || self
                    .arena
                    .last_hit
                    .is_some_and(|t| t.elapsed().as_secs_f32() < 1.25)
                || (b.outcome.is_none() && !self.battle_paused() && !self.book.reduced)
        })
    }
    pub fn draw_battle(&self, p: &mut Pen) {
        let Some(b) = self.fight() else {
            p.button(
                rect(160., 120., 190., 50.),
                HideBattle,
                "返回战区",
                Gold,
                16.,
            );
            return;
        };
        let l = self.layout;
        let w = l.w;
        let h = l.h;
        let replay_time = self.arena.replay.map(|t| t.elapsed().as_secs_f32());
        let playing = replay_time.is_some_and(|t| t < b.rounds.len() as f32 + 0.85);
        let is_viewing = self.arena.step.is_some() || playing;
        let n = self
            .arena
            .step
            .or_else(|| replay_time.map(|t| t as usize))
            .unwrap_or(b.rounds.len())
            .min(b.rounds.len());
        let turn = n.checked_sub(1).and_then(|k| b.rounds.get(k));
        let lines = b.lines_after(n);
        let live = b.outcome.is_none();
        let drill = self.arena.drill.as_ref();
        let playhead = if playing {
            replay_time.unwrap()
        } else if live {
            ((self.battle_clock() - b.start as f64) as f32 / INTERVAL as f32).max(0.)
        } else {
            n as f32
        };
        // Once a paused strike has settled, resuming the same round must not
        // re-trigger its popups or the falling figures.
        let impact = if live && n > 0 {
            let clock = playhead.fract() * INTERVAL as f32;
            self.arena.last_hit.map_or(clock, |t| {
                clock.max(t.elapsed().as_secs_f32().min(INTERVAL as f32))
            })
        } else if playing && n > 0 {
            playhead.fract() * INTERVAL as f32
        } else if self.arena.step.is_some() {
            3.
        } else {
            self.arena
                .last_hit
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(4.)
        };
        let stage = rect(0., 157., w, h - 365.);
        p.fill(rect(0., 0., w, h), DARK);
        p.fill(rect(0., 0., w, 58.), PANEL);
        p.rule(0., 57., w);
        let title = if let Some(d) = drill {
            format!("演习  /  {}", iron_harbor::drill::COURSES[d.index].title)
        } else {
            format!(
                "{}    /    {}",
                place_name(b.site),
                if overseas(b.site) {
                    "夺港战"
                } else {
                    b.kind.name()
                }
            )
        };
        p.left(
            &title,
            (89. / l.scale).max(82.),
            28.,
            314.,
            19.,
            TEXT,
            Strong,
        );
        let header = if playing {
            "战斗回放"
        } else if self.arena.step.is_some() {
            "回合检视"
        } else if live && self.battle_paused() {
            "战斗暂停"
        } else if live {
            "指挥中"
        } else {
            "战斗结束"
        };
        p.center(
            &format!(
                "{}   ·   第 {:02} 回合",
                header,
                if live || playing {
                    (n + 1).min(if playing {
                        b.rounds.len().max(1)
                    } else {
                        MAX_ROUNDS
                    })
                } else {
                    n
                }
            ),
            rect(w * 0.5 - 162., 4., 324., 50.),
            16.,
            GOLD,
            Strong,
        );
        if live {
            p.button(
                rect(w - 437., 11., 99., 37.),
                StepRound,
                "单轮   N",
                Base,
                14.,
            );
            p.button(
                rect(w - 330., 11., 86., 37.),
                Pause,
                if self.battle_paused() {
                    "继续"
                } else {
                    "暂停"
                },
                Quiet,
                14.,
            );
            p.button(
                rect(w - 235., 11., 84., 37.),
                FightSpeed,
                if self.arena.fast {
                    "4× 快速"
                } else {
                    "1× 常速"
                },
                Base,
                14.,
            );
        } else {
            p.button(
                rect(w - 245., 11., 94., 37.),
                if is_viewing { Verdict } else { Replay },
                if is_viewing { "看战果" } else { "重播" },
                Quiet,
                14.,
            );
        }
        p.button(
            rect(w - 139., 11., 119., 37.),
            HideBattle,
            if drill.is_some() {
                "返回演习"
            } else if live {
                if overseas(self.plan.dest) {
                    "返回海图"
                } else {
                    "返回战区"
                }
            } else if self.arena.from_mail {
                "返回电报"
            } else {
                "关闭"
            },
            Base,
            14.,
        );
        let mid = w / 2.;
        for (s, f) in lines.into_iter().enumerate() {
            let red = s == 1;
            let (col, bg) = if red {
                (RED, 0x3b262b)
            } else {
                (SKY, 0x123543)
            };
            let x = if red { mid } else { 0. };
            p.fill(rect(x, 58., mid, 99.), bg);
            let face = rect(if red { w - 95. } else { 17. }, 69., 76., 76.);
            if red {
                p.frame(face.inset(-2.), INK, col, 1.);
                p.image(face, &p.art.rivals[b.rival]);
            } else {
                p.portrait(b.officer, face, col);
            }
            let heading = if red {
                format!("{}   ·   {}", FLAGS[b.rival], ADVERSARIES[b.rival])
            } else if b.kind == Kind::Defend {
                "铁湾卫戍队   ·   地方守备".into()
            } else {
                format!("铁湾远征队   ·   {}", OFFICERS[b.officer])
            };
            let a = if red { mid + 63. } else { 110. };
            let width = mid - 174.;
            p.left(&heading, a, 81., width - 133., 16., TEXT, Strong);
            p.right(
                &format!("初始战力 {}", f.power),
                a + width,
                81.,
                136.,
                14.,
                col,
                Strong,
            );
            let health = if f.capacity() == 0 {
                0.
            } else {
                f.left() as f32 / f.capacity() as f32
            };
            let trail = if let Some(log) = turn {
                headcount(log.damage[s]) as f32 / f.capacity().max(1) as f32
                    * (1. - impact / 0.66).max(0.)
            } else {
                0.
            };
            let health_bar = rect(a, 100., width, 12.);
            p.bar(
                health_bar,
                health + trail,
                if trail > 0. { GOLD } else { col },
            );
            if trail > 0. {
                p.fill(rect(a, 100., width * health, 12.), col);
            }
            for j in 1..10 {
                p.wash(rect(a + width * j as f32 / 10., 100., 1., 12.), INK, 130);
            }
            p.bar(
                rect(a + width - 155., 146., 155., 4.),
                f.morale as f32 / 100.,
                if f.morale < 30 { RED } else { col },
            );
            p.left(
                &format!("生命 {} / {}", hp_text(f.left()), f.capacity() / 100),
                a,
                132.,
                width - 147.,
                13.,
                TEXT,
                Strong,
            );
            p.right(
                &format!("士气 {}   单位 {}", f.morale, headcount(f.alive())),
                a + width,
                132.,
                159.,
                13.,
                col,
                Strong,
            );
        }
        p.frame(rect(mid - 42., 82., 84., 49.), INK, 0x876641, 5.);
        p.center("VS", rect(mid - 42., 82., 84., 49.), 27., GOLD, Digits);
        if self.arena.ledger {
            self.ledger(p, stage, b);
        } else {
            p.clip(stage, |p| {
                self.stage(
                    p,
                    stage,
                    &crate::stage::Beat {
                        battle: b,
                        lines,
                        last: turn,
                        clock: playhead,
                        impact,
                        show_result: !live && !is_viewing && impact > 0.5,
                        reduced: self.book.reduced || self.arena.step.is_some(),
                    },
                );
                if let Some(event) = b.field.opening()
                    && (live || is_viewing)
                {
                    let viewing = self.arena.step.is_some();
                    let active = if viewing {
                        turn.is_some_and(|r| r.opening)
                    } else if live {
                        b.opportunity().is_some()
                    } else {
                        b.rounds.get(n).is_some_and(|r| r.opening)
                    };
                    let next = if viewing { n } else { 3 * (n / 3 + 1) };
                    if active || !viewing && next <= MAX_ROUNDS && next <= n + 2 {
                        let tag = rect(148., stage.y + 15., 265., 27.);
                        let (bg, fg) = if active { (GOLD, INK) } else { (INK, SOFT) };
                        let prefix = if active {
                            "◆ 本轮".to_string()
                        } else {
                            format!("第 {next} 轮")
                        };
                        p.wash(tag, bg, if active { 240 } else { 202 });
                        p.center(
                            &format!("{prefix}   {}", event.detail()),
                            tag,
                            13.,
                            fg,
                            Strong,
                        );
                    }
                }
                if live && let Some(d) = drill {
                    for (j, goal) in iron_harbor::drill::COURSES[d.index]
                        .goals
                        .iter()
                        .enumerate()
                    {
                        let (title, ok) = goal.progress(b);
                        let tag = rect(stage.w - 175., stage.y + 14. + j as f32 * 30., 157., 27.);
                        p.wash(tag, INK, 201);
                        p.left(
                            if ok { "★" } else { "☆" },
                            tag.x + 9.,
                            tag.y + 13.,
                            19.,
                            14.,
                            if ok { GOLD } else { SOFT },
                            Strong,
                        );
                        p.left(&title, tag.x + 32., tag.y + 13., 122., 13., TEXT, Strong);
                    }
                }
                if live || is_viewing {
                    let intent = if live {
                        b.intent()
                    } else {
                        b.rounds
                            .get(n)
                            .or(turn)
                            .map(|r| r.orders[1])
                            .unwrap_or(Move::Push)
                    };
                    let cx = stage.mid().0;
                    let tag = rect(cx - 128., stage.y + 14., 256., 36.);
                    p.frame(tag, INK, 0xaf7a4e, 3.);
                    p.center(
                        &if live {
                            format!(
                                "对方将{}    /    可用{}应对",
                                intent.name(),
                                intent.counter().name()
                            )
                        } else {
                            if self.arena.step == Some(0) {
                                "初始阵容".into()
                            } else if self.arena.step.is_some() {
                                "回合结束时的阵容".into()
                            } else {
                                "仅回放    ·    不改变结算".into()
                            }
                        },
                        tag,
                        14.,
                        GOLD,
                        Strong,
                    );
                }
                if !live && !is_viewing && impact > 0.65 {
                    let verdict = b.outcome.unwrap();
                    let (text, col) = if verdict == ResultKind::Draw {
                        ("双方覆没", RED)
                    } else if lines[0].left() == 0 {
                        ("全队覆没", RED)
                    } else {
                        (
                            verdict.name(),
                            if verdict == ResultKind::Win {
                                GOLD
                            } else {
                                RED
                            },
                        )
                    };
                    let r = rect(mid - 173., stage.y + stage.h * 0.18, 346., 119.);
                    p.wash(r.inset(-5.), INK, 197);
                    p.frame(r, PANEL, col, 4.);
                    p.center(text, rect(r.x, r.y + 6., r.w, 44.), 26., col, Strong);
                    let subtitle = if let Some(d) = drill {
                        format!(
                            "本场 {} 星    ·    最高 {} 星",
                            d.stars(),
                            self.book.medals[d.index]
                        )
                    } else if lines[0].left() == 0 && b.kind != Kind::Defend {
                        "出征单位全灭 · 指挥官休整 90 秒".into()
                    } else if b.cargo != [0; 4] {
                        format!(
                            "幸存 {}   ·   返航载货 {}",
                            headcount(lines[0].alive()),
                            b.cargo.iter().sum::<u32>()
                        )
                    } else {
                        format!("共 {} 回合    ·    幸存 {}", n, headcount(lines[0].alive()))
                    };
                    p.center(&subtitle, rect(r.x, r.y + 50., r.w, 29.), 14., TEXT, Strong);
                    p.center(b.reason(), rect(r.x, r.y + 80., r.w, 26.), 13., SOFT, Body);
                }
            });
        }
        let y = h - 208.;
        if live && !self.arena.ledger {
            let remaining = (b.next as f64 - self.battle_clock()).clamp(0., INTERVAL as f64);
            p.bar(
                rect(0., y - 6., w, 6.),
                (remaining / INTERVAL as f64) as f32,
                GOLD,
            );
        }
        for (s, f) in lines.iter().copied().enumerate() {
            let x = mid * s as f32;
            let col = if s == 0 { SKY } else { RED };
            let lost = f.dead();
            let lane = (mid - 32.) / 3.;
            for k in 0..3 {
                let a = x + 16. + lane * k as f32;
                let unit = if k == 0 {
                    1 + s * 4
                } else if k == 1 {
                    8 + s * 2
                } else {
                    12 + s
                };
                p.image(rect(a, y + 8., 47., 47.), &p.art.units[unit]);
                let n = f.alive()[k] as usize;
                let extra = n.saturating_sub(crate::stage::VISIBLE[k]);
                let label = if extra == 0 {
                    format!("{} × {n}", UNITS[k])
                } else {
                    format!("{} {n} · 后备 {extra}", UNITS[k])
                };
                p.left(
                    &label,
                    a + 49.,
                    y + 20.,
                    lane - 45.,
                    if extra == 0 { 14. } else { 13. },
                    TEXT,
                    Strong,
                );
                p.left(
                    &format!(
                        "{} {}  /  {}",
                        if k == 2 { "损毁" } else { "阵亡" },
                        lost[k],
                        f.start[k]
                    ),
                    a + 49.,
                    y + 41.,
                    lane - 45.,
                    12.,
                    if lost[k] > 0 { RED } else { SOFT },
                    Body,
                );
                p.bar(
                    rect(a + 4., y + 59., lane - 12., 4.),
                    f.hp[k] as f32 / (f.start[k] * HP[k]).max(1) as f32,
                    col,
                );
            }
        }
        p.fill(rect(0., y + 73., w, 37.), INK);
        if let Some(turn) = turn {
            for s in 0..2 {
                let side = if s == 0 { "我方" } else { "敌方" };
                let fell = turn.fallen[s];
                let effect = if turn.opening
                    && b.field
                        .opening()
                        .is_some_and(|e| e.tactic == turn.orders[s])
                {
                    "◆ "
                } else {
                    ""
                };
                let text = format!(
                    "{effect}{} {}    受损 {}    阵亡 {}    车辆损毁 {}{}",
                    side,
                    turn.orders[s].name(),
                    hp_text(headcount(turn.damage[s])),
                    fell[0] + fell[1],
                    fell[2],
                    if s == 0 {
                        round_tag(turn, b.officer)
                    } else {
                        String::new()
                    }
                );
                p.center(
                    &text,
                    rect(s as f32 * mid, y + 73., mid, 37.),
                    if text.chars().count() > 48 { 13. } else { 14. },
                    if s == 0 { SKY } else { RED },
                    Strong,
                );
            }
        } else {
            p.center(
                if drill.is_some() {
                    "演习模式   ·   本场阵亡不会计入战役"
                } else {
                    "双方进入战场   ·   生命归零的单位永久损失"
                },
                rect(0., y + 73., w, 37.),
                14.,
                SOFT,
                Strong,
            );
        }
        self.command_bar(p, b, rect(0., h - 98., w, 98.), n, is_viewing);
    }

    fn command_bar(&self, p: &mut Pen, b: &Battle, r: Rect, n: usize, viewing: bool) {
        let w = r.w;
        let cy = r.y + 18.;
        let bottom = r.y + 40.;
        if b.outcome.is_some() {
            let [blue, red] = b.lines_after(n).map(Force::dead);
            let report = if viewing {
                format!(
                    "截至本轮    我方损车 {} 辆   ·   敌方损车 {} 辆",
                    blue[2], red[2]
                )
            } else if let Some(d) = &self.arena.drill {
                d.summary()
            } else if b.cargo != [0; 4] {
                cargo_text(b.cargo)
            } else if b.kind == Kind::Defend {
                "地方守备损失与远征军分开登记".into()
            } else {
                if b.line[0].left() == 0 {
                    "远征队已全灭，没有物资返港".into()
                } else {
                    "幸存者返航，阵亡单位不再归队".into()
                }
            };
            p.left(&report, 25., cy, w - 700., 14., SOFT, Strong);
            p.right(
                if self.arena.drill.is_some() {
                    "演习不影响战役"
                } else {
                    "查看战果时暂停计时"
                },
                w - 25.,
                cy,
                225.,
                13.,
                SOFT,
                Body,
            );
            if !self.arena.ledger && !b.rounds.is_empty() {
                let start = w - 555.;
                p.right("逐轮  ←  →", start - 10., cy, 100., 12., MUTED, Strong);
                for j in 0..=b.rounds.len() {
                    let mark = rect(start + j as f32 * 31., cy - 12., 28., 24.);
                    let active = j == n;
                    let skill = j > 0 && b.rounds[j - 1].special;
                    let hover = p.hover == Some(FocusRound(j));
                    let c = if active {
                        GOLD
                    } else if skill {
                        0xcb8c43
                    } else {
                        LINE
                    };
                    p.frame(
                        mark,
                        if active {
                            GOLD
                        } else if hover {
                            LITE
                        } else {
                            DARK
                        },
                        c,
                        3.,
                    );
                    let txt = if j == 0 { "始".into() } else { j.to_string() };
                    p.center(
                        &txt,
                        mark,
                        12.,
                        if active {
                            INK
                        } else if skill {
                            GOLD
                        } else {
                            TEXT
                        },
                        Strong,
                    );
                    p.hit(mark, FocusRound(j));
                }
            }
            p.left(
                &format!(
                    "我军累计阵亡 {} 人  ·  敌军累计阵亡 {} 人",
                    blue[0] + blue[1],
                    red[0] + red[1]
                ),
                25.,
                bottom + 22.,
                350.,
                16.,
                TEXT,
                Strong,
            );
            let another = self.game().front.live.iter().any(|other| other.id != b.id);
            if self.arena.drill.is_some() {
                p.button(
                    rect(w - 730., bottom, 150., 44.),
                    BeginDrill(false),
                    "再来一场",
                    Active,
                    15.,
                );
            } else if another {
                p.button(
                    rect(w - 730., bottom, 150., 44.),
                    NextBattle,
                    "转到另一场",
                    Active,
                    14.,
                );
            }
            p.button(
                rect(w - 567., bottom, 146., 44.),
                Replay,
                "播放交锋",
                Base,
                15.,
            );
            p.button(
                rect(w - 407., bottom, 168., 44.),
                ShowLedger,
                if self.arena.ledger {
                    "返回画面"
                } else {
                    "逐轮明细"
                },
                Base,
                15.,
            );
            p.button(
                rect(w - 225., bottom, 200., 44.),
                HideBattle,
                if self.arena.drill.is_some() {
                    "选择演习  ›"
                } else if self.arena.victory {
                    "战役结算   ›"
                } else if self.arena.from_mail {
                    "返回电报"
                } else {
                    if overseas(self.plan.dest) {
                        "返回海图  ›"
                    } else {
                        "返回战区   ›"
                    }
                },
                Gold,
                15.,
            );
            return;
        }
        p.left("气势", 21., cy, 44., 14., GOLD, Strong);
        for i in 0..3 {
            let active = b.focus > i;
            let a = rect(66. + (i * 29) as f32, cy - 6., 25., 12.);
            p.frame(
                a,
                if active { GOLD } else { DARK },
                if active { 0xffdf85 } else { LINE },
                1.,
            );
        }
        let msg = if b.special {
            format!("{} · 下一轮发动", SIGNATURES[b.officer].0)
        } else if b.focus == 3 || p.hover == Some(Special) {
            format!("{}    {}", SIGNATURES[b.officer].0, SIGNATURES[b.officer].1)
        } else {
            "每轮 +1，克制额外 +1   ·   满 3 格可发动特技".to_string()
        };
        p.left(
            &msg,
            166.,
            cy,
            w - 554.,
            14.,
            if b.focus == 3 { GOLD } else { SOFT },
            Strong,
        );
        let other = self.arena.drill.is_none() && self.game().front.live.len() > 1;
        if other {
            p.button(
                rect(w - 365., r.y + 4., 131., 30.),
                NextBattle,
                "切换战斗",
                Active,
                13.,
            );
        }
        p.right(
            if self.arena.confirm_exit {
                "再次点击确认撤退"
            } else {
                "鼓舞仅一次，士气 +22"
            },
            w - 22.,
            cy,
            203.,
            13.,
            if self.arena.confirm_exit { RED } else { GOLD },
            Strong,
        );
        let gap = 9.;
        let cell = (w - 42. - gap * 7.) / 8.;
        let tech = format!("{}  5", SIGNATURES[b.officer].0);
        for (i, (act, title, style)) in [
            (
                Tactic(None),
                "自动指挥  0",
                if b.choice.is_none() { Active } else { Base },
            ),
            (Tactic(Some(Move::Push)), "突进   1", Base),
            (Tactic(Some(Move::Brace)), "固守   2", Base),
            (Tactic(Some(Move::Feint)), "牵制   3", Base),
            (
                Rally,
                if b.rallied {
                    "鼓舞已用"
                } else if b.rally {
                    "鼓舞待命"
                } else {
                    "鼓舞   4"
                },
                if b.rallied || b.rally { Disabled } else { Gold },
            ),
            (
                Special,
                if b.special {
                    "特技待命"
                } else {
                    tech.as_str()
                },
                if b.special {
                    Active
                } else if b.focus >= 3 {
                    Gold
                } else {
                    Disabled
                },
            ),
            (
                ShowLedger,
                if self.arena.ledger {
                    "战场画面"
                } else {
                    "回合明细"
                },
                Base,
            ),
            (
                PullBack,
                if self.arena.drill.is_some() {
                    "退出演习"
                } else if self.arena.confirm_exit {
                    "确认撤退"
                } else {
                    "撤退"
                },
                Danger,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = rect(21. + (cell + gap) * i as f32, bottom, cell, 44.);
            let active = act == Tactic(b.choice);
            p.button(rect, act, title, if active { Active } else { style }, 15.);
            half_hit(p, rect, active);
        }
    }
    fn ledger(&self, p: &mut Pen, area: Rect, b: &Battle) {
        p.fill(area, 0x122431);
        let title_y = area.y + 19.;
        let w = area.w;
        for (k, caption) in [
            "回合",
            "我方指令",
            "受损 / +整修",
            "我阵亡 / 损车",
            "敌方指令",
            "敌方损伤",
            "敌阵亡 / 损车",
            "士气 我 / 敌",
        ]
        .iter()
        .enumerate()
        {
            p.center(
                caption,
                rect(w * k as f32 / 8., title_y - 16., w / 8., 32.),
                13.5,
                SOFT,
                Strong,
            );
        }
        let step = (area.h - 64.) / MAX_ROUNDS as f32;
        for (i, r) in b.rounds.iter().enumerate() {
            let y = area.y + 40. + i as f32 * step;
            let row = rect(12., y, w - 24., step - 1.);
            let interactive = b.outcome.is_some();
            let hover = p.hover == Some(FocusRound(i + 1));
            p.fill(
                row,
                if hover {
                    LITE
                } else if i % 2 == 0 {
                    PANEL
                } else {
                    DARK
                },
            );
            if interactive {
                p.hit(row, FocusRound(i + 1));
            }
            let lost = |side: usize| {
                format!(
                    "{} / {}",
                    r.fallen[side][0] + r.fallen[side][1],
                    r.fallen[side][2]
                )
            };
            let cells = [
                format!("{:02}{}", i + 1, if r.opening { "  ◆" } else { "" }),
                format!(
                    "{}{}",
                    r.orders[0].name(),
                    match (r.special, r.rallied) {
                        (true, true) => " ★ +",
                        (true, false) => " ★",
                        (false, true) => " +",
                        _ => "",
                    }
                ),
                if r.restored != [0; 3] {
                    format!(
                        "{} / +{}",
                        hp_text(headcount(r.damage[0])),
                        hp_text(headcount(r.restored))
                    )
                } else {
                    hp_text(headcount(r.damage[0]))
                },
                lost(0),
                r.orders[1].name().into(),
                hp_text(headcount(r.damage[1])),
                lost(1),
                format!("{} / {}", r.after[0].morale, r.after[1].morale),
            ];
            for (k, text) in cells.iter().enumerate() {
                p.center(
                    text,
                    rect(w * k as f32 / 8., y, w / 8., step - 1.),
                    14.,
                    match k {
                        0 if r.opening => GOLD,
                        1..=3 => SKY,
                        4..=6 => RED,
                        _ => TEXT,
                    },
                    Strong,
                );
            }
        }
        p.center(
            if b.outcome.is_some() {
                "点选一轮查看阵容    ·    ◆ 战场事件    ★ 指挥官特技    + 鼓舞"
            } else {
                if self.battle_paused() {
                    "已暂停，可选指令后按 N 结算一轮"
                } else {
                    "双方每两秒同时结算一次，查看明细时战斗继续"
                }
            },
            rect(0., area.y + area.h - 24., w, 22.),
            12.,
            SOFT,
            Body,
        );
    }
}
