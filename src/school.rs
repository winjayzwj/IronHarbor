//! Practice selection, its independent clock and the local best scores.
use crate::{
    arena::Arena,
    draw::*,
    ui::{Action::*, Harbor, Tab},
};
use Button::*;
use Face::*;
use iron_harbor::{
    combat::*,
    drill::{COURSES, Drill},
    world::*,
};

fn stars(p: &mut Pen, x: f32, y: f32, n: u8) {
    for k in 0..3 {
        p.center(
            "★",
            rect(x + k as f32 * 18., y - 11., 18., 22.),
            15.,
            if k < n { GOLD } else { 0x576879 },
            Strong,
        );
    }
}
impl Harbor {
    pub fn begin_drill(&mut self, step: bool) {
        let practice = self.tab == Tab::Drills || self.arena.drill.is_some();
        if !practice {
            return;
        }
        self.arena = Arena {
            drill: Some(Drill::start(self.course, self.instructor, step)),
            ..Default::default()
        };
        self.open(Tab::Combat);
        self.cue(5);
    }
    pub fn tick_drill(&mut self, dt: f64) {
        let Some(d) = self.arena.drill.as_mut() else {
            return;
        };
        if d.battle.outcome.is_some() {
            self.arena.replay_tick();
            return;
        }
        if d.advance(dt * if self.arena.fast { 4. } else { 1. }) {
            let best = &mut self.book.medals[d.index];
            let stars = d.stars();
            if stars > *best {
                *best = stars;
                self.persist();
            }
            self.arena.last_hit = Some(std::time::Instant::now());
            self.cue(self.round_sound());
        }
    }
    pub fn drill_dialog(&self, p: &mut Pen, r: Rect) {
        let (x, y) = (r.x, r.y);
        let chosen = COURSES[self.course];
        p.left("选择战场", x, y + 13., 168., 17., TEXT, Strong);
        p.right("←   →   切换演习", x + 583., y + 13., 223., 13., SOFT, Body);
        for (i, c) in COURSES.iter().enumerate() {
            let row = rect(
                x + (i % 2) as f32 * 296.,
                y + 39. + (i / 2) as f32 * 144.,
                285.,
                133.,
            );
            let now = i == self.course;
            let hover = p.hover == Some(Lesson(i));
            let col = if now {
                GOLD
            } else if hover {
                SKY
            } else {
                LINE
            };
            p.frame(row, if now { 0x353c38 } else { DARK }, col, 3.);
            let view = rect(row.x + 3., row.y + 3., row.w - 6., 89.);
            p.clip(view, |p| {
                let field = p.art.field(c.field);
                p.image(rect(view.x, view.y - 25., view.w, view.w * 0.5), field);
                for j in 0..7 {
                    p.wash(
                        rect(view.x, view.y + view.h - (7 - j) as f32 * 6., view.w, 6.),
                        INK,
                        20 + j * 27,
                    );
                }
                let tag = rect(view.x + 7., view.y + 7., 38., 23.);
                p.frame(tag, INK, if now { GOLD } else { MUTED }, 2.);
                p.center(
                    &format!("{:02}", i + 1),
                    tag,
                    12.,
                    if now { GOLD } else { TEXT },
                    Mono,
                );
                p.left(
                    c.title,
                    view.x + 10.,
                    view.y + view.h - 16.,
                    156.,
                    17.,
                    TEXT,
                    Strong,
                );
                stars(
                    p,
                    view.x + view.w - 66.,
                    view.y + view.h - 16.,
                    self.book.medals[i],
                );
            });
            p.left(
                c.field.name(),
                row.x + 12.,
                row.y + 111.,
                138.,
                13.,
                if now { GOLD } else { SOFT },
                Strong,
            );
            p.right(
                &format!("对手  {}", c.power[1]),
                row.x + row.w - 12.,
                row.y + 111.,
                122.,
                13.,
                RED,
                Strong,
            );
            if now {
                p.fill(rect(row.x + 1., row.y + 1., 3., row.h - 2.), GOLD);
            }
            p.hit(row, Lesson(i));
        }
        let a = x + 605.;
        let w = r.w - 605.;
        p.left("选择指挥官", a, y + 13., 156., 17., TEXT, Strong);
        p.right("数字键   1 – 4", a + w, y + 13., 137., 13., SOFT, Body);
        let stride = (w + 10.) / 4.;
        for (i, name) in OFFICERS.iter().enumerate() {
            let u = rect(a + i as f32 * stride, y + 39., stride - 10., stride - 10.);
            let now = i == self.instructor;
            let col = if now {
                GOLD
            } else if p.hover == Some(Instructor(i)) {
                SKY
            } else {
                LINE
            };
            p.portrait(i, u, col);
            p.center(
                name,
                rect(u.x, u.y + u.h + 5., u.w, 22.),
                14.,
                if now { GOLD } else { SOFT },
                Strong,
            );
            p.hit(rect(u.x, u.y, u.w, u.h + 29.), Instructor(i));
        }
        let (skill, effect) = SIGNATURES[self.instructor];
        p.left(skill, a, y + 154., 100., 15., GOLD, Strong);
        p.left(effect, a + 81., y + 154., w - 81., 13., TEXT, Body);
        p.rule(a, y + 177., w);
        p.image(rect(a, y + 195., 66., 66.), &p.art.rivals[chosen.rival]);
        p.left(
            &format!(
                "{}   ·   {}",
                FLAGS[chosen.rival], ADVERSARIES[chosen.rival]
            ),
            a + 82.,
            y + 205.,
            w - 84.,
            16.,
            RED,
            Strong,
        );
        p.left(
            &format!(
                "战力    我 {}     /     敌 {}",
                chosen.power[0], chosen.power[1]
            ),
            a + 82.,
            y + 232.,
            w - 84.,
            14.,
            TEXT,
            Strong,
        );
        let [s, e, v] = chosen.crew;
        p.left(
            &format!("卫队 {s}   工兵 {e}   卡车 {v}"),
            a + 82.,
            y + 256.,
            w - 84.,
            13.,
            SOFT,
            Body,
        );
        p.rule(a, y + 284., w);
        p.left("达成目标", a, y + 313., 141., 16., TEXT, Strong);
        p.right("获胜后计星", a + w, y + 313., 121., 13., SOFT, Body);
        for (i, v) in [
            "赢得演习".into(),
            chosen.goals[0].description(),
            chosen.goals[1].description(),
        ]
        .iter()
        .enumerate()
        {
            let sy = y + 347. + i as f32 * 32.;
            p.left("★", a, sy, 23., 16., GOLD, Strong);
            p.left(v, a + 30., sy, w - 32., 14., TEXT, Body);
        }
        p.rule(x, y + 469., r.w);
        p.left(
            "演习期间战役暂停，兵力、物资和战报均不受影响。",
            x,
            y + 496.,
            544.,
            14.,
            TEXT,
            Strong,
        );
        if let Some(event) = chosen.field.opening() {
            p.left(
                &format!(
                    "第 3、6、9 轮    ◆    {}    ·    双方均可触发",
                    event.detail()
                ),
                x,
                y + 521.,
                560.,
                13.,
                GOLD,
                Strong,
            );
        }
        p.button(
            rect(a, y + 487., w * 0.43, 48.),
            BeginDrill(true),
            "单轮模式  N",
            Base,
            14.,
        );
        p.button(
            rect(a + w * 0.43 + 10., y + 487., w * 0.57 - 10., 48.),
            BeginDrill(false),
            if cfg!(target_os = "windows") {
                "开始演习   Enter"
            } else {
                "开始演习   ↵"
            },
            Gold,
            15.,
        );
    }
}
