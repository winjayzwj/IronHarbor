//! Frame choreography is computed from the battle clock and stored rounds.
//! No random number or animation timer here can change the simulation.
use crate::{draw::*, ui::Harbor};
use iron_harbor::{combat::*, terrain::roll};

pub const VISIBLE: [usize; 3] = [18, 14, 4];
fn ramp(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn bell(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    4. * v * (1. - v)
}

pub struct Beat<'a> {
    pub battle: &'a Battle,
    pub lines: [Force; 2],
    pub last: Option<&'a Round>,
    pub clock: f32,
    pub impact: f32,
    pub show_result: bool,
    pub reduced: bool,
}
impl Beat<'_> {
    fn stance(&self, side: usize) -> Move {
        let b = self.battle;
        if let Some(r) = self.last
            && (self.impact < 0.54 || self.reduced && b.outcome.is_some())
        {
            return r.orders[side];
        }
        if b.outcome.is_none() {
            if side == 0 { b.commander() } else { b.intent() }
        } else {
            b.rounds
                .get(self.clock as usize)
                .or(self.last)
                .map_or(Move::Brace, |r| r.orders[side])
        }
    }
    fn won(&self, side: usize) -> bool {
        self.show_result
            && matches!(
                (side, self.battle.outcome),
                (0, Some(ResultKind::Win)) | (1, Some(ResultKind::Loss | ResultKind::Withdraw))
            )
    }
    fn travel(&self, s: usize, rank: usize, col: usize) -> (f32, f32) {
        if self.reduced || self.show_result {
            return (0., 0.);
        }
        // A staggered takeoff, near-simultaneous contact, and damped recovery.
        let delay = (rank as f32 * 0.055 + col as f32 * 0.008).min(0.15);
        let progress = self.clock.fract();
        let rise = ramp((progress - 0.38 - delay) / (0.60 - delay));
        let recover = 1. - ramp((self.impact - 0.045 - delay) / 0.48);
        let surge = rise.max(recover);
        let recoil = bell((self.impact - 0.03 - delay) / 0.44);
        let brace = self.stance(s) == Move::Brace;
        (
            surge * if brace { 0.45 } else { 1. },
            recoil * if brace { 0.3 } else { 1. },
        )
    }
}

impl Harbor {
    pub fn stage(&self, p: &mut Pen, r: Rect, beat: &Beat) {
        let b = beat.battle;
        let field = if b.field == Field::Legacy {
            if self.game().winter {
                Field::Snow
            } else {
                Field::Valley
            }
        } else {
            b.field
        };
        let texture = p.art.field(field);
        let focus = if beat.reduced { 0. } else { beat.clock.fract() };
        let burst = if beat.reduced {
            0.
        } else {
            (1. - beat.impact * 3.9).max(0.)
        };
        let pulse = if beat.reduced {
            0.
        } else {
            ramp((focus - 0.62) / 0.38).max((1. - beat.impact * 2.7).max(0.))
        };
        let shift = (beat.impact * 117.).sin() * burst * 3.5;
        let depth = match field {
            Field::Rail => 0.92,
            Field::Port | Field::Dunes | Field::Jungle => 0.82,
            _ => 0.25,
        };
        let tw =
            (r.w + 12.).max(r.h * if depth > 0.5 { 2.95 } else { 2.05 }) * (1. + 0.022 * pulse);
        let scene = rect(
            (r.w - tw) * 0.5 + shift,
            r.y - (tw * 0.5 - r.h) * depth,
            tw,
            tw * 0.5,
        );
        p.image(scene, texture);
        // Atmospheric effects have separate depths and velocities. Rain and snow
        // are anchored to the stage, not to moving ground units.
        if !beat.reduced {
            self.weather(p, r, field, beat.clock * 2., b.seed);
        }
        let cx = r.mid().0;
        let name = rect(17., r.y + 15., 123., 27.);
        p.wash(name, INK, 201);
        p.center(field.name(), name, 13., TEXT, Face::Strong);
        let team_power = beat.lines.map(|l| l.remaining_bp());
        let lead = (team_power[0] as f32 - team_power[1] as f32) / 10_000.;
        let center = cx + lead * 0.035 * r.w + shift;
        // The rear lane is occluded naturally by the next rank.
        for (row, lane) in [2, 1, 0].into_iter().enumerate() {
            let feet = r.y + r.h * [0.545, 0.711, 0.935][row];
            self.rank(
                p,
                beat,
                LinePos {
                    center,
                    feet,
                    lane,
                    r,
                },
                0,
            );
            self.rank(
                p,
                beat,
                LinePos {
                    center,
                    feet,
                    lane,
                    r,
                },
                1,
            );
        }
        if let Some(last) = beat.last {
            if (last.rallied || last.special) && beat.impact < 1.20 && !beat.show_result {
                let col = if last.special { GOLD } else { MINT };
                let banner = rect(22., r.y + 55., 220., 39.);
                p.frame(banner, INK, col, 4.);
                p.center(
                    &format!(
                        "{}   ·   {}",
                        iron_harbor::world::OFFICERS[b.officer],
                        if last.special {
                            SIGNATURES[b.officer].0
                        } else {
                            "全队鼓舞"
                        }
                    ),
                    banner,
                    15.,
                    col,
                    Face::Strong,
                );
            }
            if last.special && !beat.reduced && beat.impact < 0.86 && !beat.show_result {
                self.signature_fx(p, r, beat, center);
            }
            if !beat.reduced && beat.impact < 0.58 {
                let t = beat.impact;
                let y = r.y + r.h * 0.825;
                let s = bell((t + 0.035) / 0.50) * r.h * if last.special { 0.39 } else { 0.29 };
                if s > 2. {
                    p.image(rect(center - s / 2., y - s / 2., s, s), &p.art.gestures[12]);
                }
                for j in 0..24 {
                    let a = j as f32 * 2.399;
                    let len = 62. + (j % 9) as f32 * 13.;
                    let d = (1. - (-5. * t).exp()) * len;
                    let x = center + a.cos() * d;
                    let h = y + a.sin() * d * 0.7 + 140. * t * t;
                    let alpha = (255. * (1. - t / 0.58)) as u8;
                    let length = if j % 4 == 0 { 7. } else { 3. };
                    p.wash(
                        rect(x, h, length, 3.),
                        if j % 2 == 0 { GOLD } else { TEXT },
                        alpha,
                    );
                }
                if last.special {
                    p.wash(r, 0xffd35a, (burst * 45.) as u8);
                }
            }
            // Floating labels are composited last, so new ranks never obscure them.
            if beat.impact < 0.91 && !beat.reduced && !beat.show_result {
                for s in 0..2 {
                    let side = if s == 0 { -1. } else { 1. };
                    let d = headcount(last.damage[s]);
                    let lost = last.fallen[s][0] + last.fallen[s][1];
                    if d == 0 {
                        continue;
                    }
                    let x = center + side * r.w * 0.18;
                    let y = r.y + r.h * 0.43 - ramp(beat.impact) * r.h * 0.17;
                    let badge = rect(x - 78., y, 156., 36.);
                    p.wash(badge, INK, 210);
                    let hit = if lost > 0 {
                        format!("阵亡 {lost}")
                    } else if last.fallen[s][2] > 0 {
                        format!("损车 {}", last.fallen[s][2])
                    } else if last.orders[s].beats(last.orders[1 - s]) {
                        "克制".into()
                    } else {
                        "受损".into()
                    };
                    p.center(
                        &format!("−{}.{:02}  ·  {}", d / 100, d % 100, hit),
                        badge,
                        15.,
                        if lost > 0 { RED } else { GOLD },
                        Face::Strong,
                    );
                }
            }
        }
        if !beat.reduced && field == Field::Rail {
            for i in 0..37 {
                let x = (i as f32 * 173.3 - beat.clock * 184.).rem_euclid(r.w);
                let y = r.y + (i as f32 * 251.5 + beat.clock * 732.).rem_euclid(r.h);
                p.wash(rect(x, y, 1.6, 11.), 0xc3e9ff, 69);
            }
        }
    }
    fn signature_fx(&self, p: &mut Pen, r: Rect, beat: &Beat, cx: f32) {
        let t = beat.impact / 0.86;
        let a = bell(t);
        let alpha = (a * 235.) as u8;
        let mode = beat.battle.officer;
        let ally = cx - r.w * 0.21;
        let level = r.y + r.h * 0.72;
        match mode {
            // Directional pennants cross the front as the units advance.
            0 => {
                for i in 0..4 {
                    let x = ally + t * r.w * 0.27 - i as f32 * 18.;
                    let y = level + r.h * 0.11;
                    for k in -5i32..=5 {
                        p.wash(
                            rect(x - k.abs() as f32 * 3., y + k as f32 * 4., 7., 4.),
                            if i % 2 == 0 { GOLD } else { TEXT },
                            alpha,
                        );
                    }
                }
            }
            // Separate protective rings follow all the surviving ranks.
            1 => {
                for (i, y) in [0.92, 0.71, 0.54].into_iter().enumerate() {
                    if beat.lines[0].alive()[i] == 0 {
                        continue;
                    }
                    for k in 0..42 {
                        let angle = k as f32 * std::f32::consts::TAU / 42. + t * 1.35;
                        let radius = r.w * (0.12 + t * 0.054);
                        let x = ally + radius * angle.cos();
                        let h = r.y + y * r.h + radius * 0.15 * angle.sin() - 12. * t;
                        p.wash(
                            rect(x, h, 9., 3.),
                            if k % 4 == 0 { TEXT } else { SKY },
                            alpha,
                        );
                    }
                }
            }
            // Each repair glyph originates on a rank that actually regained HP.
            2 => {
                let Some(last) = beat.last else {
                    return;
                };
                for (i, hp) in last.restored.iter().enumerate() {
                    if *hp == 0 {
                        continue;
                    }
                    for j in 0..4 {
                        let x = ally + (j as f32 - 1.5) * r.w * 0.062;
                        let y = r.y + r.h * (0.84 - i as f32 * 0.19) - t * 69.
                            + (j as f32 * 5.).sin() * 13.;
                        p.wash(rect(x - 2., y - 7., 5., 15.), MINT, alpha);
                        p.wash(rect(x - 7., y - 2., 15., 5.), MINT, alpha);
                    }
                }
            }
            // A radio ripple crosses the enemy instead of a healing effect.
            _ => {
                for j in 0..3 {
                    let wave = (t * 1.22 - j as f32 * 0.13).clamp(0., 1.);
                    for k in -14..=14 {
                        let theta = k as f32 * 0.043;
                        let radius = r.w * 0.31 * wave;
                        let x = cx + radius * theta.cos();
                        let y = level + radius * theta.sin();
                        p.wash(
                            rect(x, y, 4., 7.),
                            if j == 1 { GOLD } else { 0xe6caff },
                            (bell(wave) * 210.) as u8,
                        );
                    }
                }
            }
        }
    }
    fn weather(&self, p: &mut Pen, r: Rect, f: Field, t: f32, seed: u32) {
        let n = match f {
            Field::Snow => 89,
            Field::Rail => 78,
            Field::Dunes => 57,
            _ => 31,
        };
        for k in 0..n {
            let v = roll(k, 4, seed);
            let base_x = (v % 8192) as f32 / 8192. * r.w;
            let base_y = (v >> 16) as f32 / 65536. * r.h;
            let d = 1. + (v % 3) as f32 * 0.51;
            let x = |speed: f32| (base_x + speed * d * t).rem_euclid(r.w);
            let y = |speed: f32| r.y + (base_y + speed * d * t).rem_euclid(r.h);
            match f {
                Field::Snow => {
                    p.wash(
                        rect(x(14.) + 6. * (t + k as f32).sin(), y(31.), d + 0.4, d + 0.4),
                        0xfcffff,
                        201,
                    );
                }
                Field::Rail => {
                    let (a, b) = (x(-49.), y(197.));
                    p.wash(rect(a, b, 1., d * 3.), 0xb3efff, 115);
                    p.wash(rect(a - 1., b + d * 3., 1., d * 3.), 0xb3efff, 94);
                    if (t * 2. + k as f32).fract() < 0.19 {
                        p.wash(
                            rect(a, r.y + r.h * 0.56 + base_y * 0.42, d * 5., 1.),
                            0xaad6f6,
                            111,
                        );
                    }
                }
                Field::Dunes => {
                    p.wash(
                        rect(x(-72.), r.y + r.h * 0.34 + base_y * 0.65, d * 11., d),
                        0xffe09d,
                        94,
                    );
                }
                Field::Jungle => {
                    p.wash(
                        rect(x(19.) + 5. * (t * 2. + k as f32).sin(), y(-25.), d * 1.5, d),
                        if k % 2 == 0 { 0xff7825 } else { 0xffdb6a },
                        209,
                    );
                }
                _ => {
                    let a = (t * 1.6 + k as f32).sin().max(0.);
                    p.wash(rect(x(6.), y(-6.), d * 2., d), 0xfff5b4, (a * 167.) as u8);
                }
            }
        }
    }
    fn rank(&self, p: &mut Pen, beat: &Beat, pos: LinePos, s: usize) {
        let LinePos {
            center,
            feet,
            lane,
            r,
        } = pos;
        let f = beat.lines[s];
        let n = f.alive()[lane] as usize;
        let dir = if s == 0 { 1. } else { -1. };
        let size = (r.h * 0.168).clamp(52., 90.).min(r.w * 0.072);
        let spacing = (size * 0.70).min(r.w * 0.039);
        let columns = [9usize, 7, 4][lane];
        let visible = n.min(VISIBLE[lane]);
        let stance = beat.stance(s);
        let color = if s == 0 { SKY } else { RED };
        let base = center - dir * [0.104, 0.164, 0.221][lane] * r.w;
        let recent = beat.last.map_or(0, |round| round.fallen[s][lane]);
        let visible_loss = if beat.reduced {
            0
        } else {
            recent.min(3) as usize
        };
        let time = beat.impact;
        for j in (0..visible).rev() {
            let (col, rank) = (j % columns, j / columns);
            let jitter = roll(j as i32, (s * 19 + lane) as i32, beat.battle.seed);
            let cycle = (jitter % 97) as f32 / 97.;
            let w = size
                * if lane == 2 {
                    1.23
                } else if rank == 1 {
                    0.91
                } else {
                    1.
                };
            let (advance, recoil) = beat.travel(s, rank, col);
            let route = if stance == Move::Feint {
                dir * size * 0.30 * bell(advance)
            } else {
                0.
            };
            let trail = col as f32 + rank as f32 * 0.45;
            let x = base - dir * trail * spacing * if lane == 2 { 1.72 } else { 1. }
                + dir * (advance * r.w * [0.088, 0.052, 0.012][lane] - recoil * size * 0.31)
                + route;
            let y = feet
                - r.h * ((col % 2) as f32 * 0.024 + rank as f32 * 0.073)
                - if stance == Move::Feint {
                    bell(advance) * size * 0.29
                } else {
                    0.
                }
                + cycle * 4.;
            let walk = if beat.reduced || beat.show_result {
                0.
            } else {
                beat.clock * (15.8 + cycle * 1.1) + cycle
            };
            let k = walk as usize % 4;
            let march = if lane == 0 {
                4 * s + k
            } else if lane == 1 {
                8 + 2 * s + k % 2
            } else {
                12 + s
            };
            let dash = stance == Move::Push && advance > 0.63;
            let flinch = recoil > 0.44 && (j + 1) % 3 != 0;
            let winner = beat.won(s);
            let cell = match lane {
                0 if winner => Some(s * 4 + 3),
                0 if flinch => Some(s * 4 + 2),
                0 if stance == Move::Brace || beat.show_result => Some(s * 4),
                0 if dash => Some(s * 4 + 1),
                1 if winner => Some(9 + s * 2),
                1 if stance == Move::Brace || beat.show_result => Some(8 + s * 2),
                _ => None,
            };
            let bob = if beat.reduced {
                0.
            } else if winner {
                bell(((beat.clock + time) * 2.1 + cycle).fract()) * 4.
            } else if cell.is_some() {
                1.6 * (walk * 0.43).sin().abs()
            } else if lane == 2 {
                (walk * 0.7).sin().abs() * 1.1
            } else {
                bell(walk.fract()) * 3.4
            };
            let jump = if lane == 0 && stance == Move::Feint {
                bell(advance) * w * 0.134
            } else {
                0.
            };
            if !beat.reduced && col % 3 == 1 && advance > 0.22 && lane != 2 {
                let d = bell(advance) * w * 0.58;
                if d > 1. {
                    p.image(
                        rect(x - dir * w * 0.51 - d * 0.5, y - d * 0.65, d, d),
                        &p.art.gestures[13],
                    );
                }
            }
            p.wash(rect(x - w * 0.36, y - 4., w * 0.72, 6.), 0x17212e, 93);
            p.wash(rect(x - w * 0.27, y - 6., w * 0.54, 8.), 0x131822, 64);
            let src = cell.map_or(&p.art.units[march], |i| &p.art.gestures[i]);
            p.image(
                rect(
                    x - w * 0.5,
                    y - w * if lane == 2 { 0.84 } else { 0.945 } - bob - jump,
                    w,
                    w,
                ),
                src,
            );
            if j == 0 && lane == 0 && stance == Move::Brace && !beat.show_result {
                let a = x + dir * w * 0.26;
                for k in 0..12 {
                    let angle = (k as f32 - 5.5) * 0.18;
                    p.wash(
                        rect(
                            a + dir * angle.cos() * 13.,
                            y - w * 0.46 + angle.sin() * w * 0.44,
                            4.,
                            w * 0.09,
                        ),
                        color,
                        184,
                    );
                }
            }
            if j == 0 && lane == 0 && advance > 0.61 && stance != Move::Brace && !beat.reduced {
                let extent = w * (advance - 0.61) * 2.9;
                let arc = if s == 0 {
                    &p.art.gestures[14]
                } else {
                    &p.art.swish
                };
                p.image(
                    rect(
                        x + dir * w * 0.37 - extent / 2.,
                        y - w * 0.6 - extent / 2.,
                        extent,
                        extent,
                    ),
                    arc,
                );
            }
        }
        if !beat.reduced && time < 0.72 {
            for k in 0..visible_loss {
                let x = base - dir * (k as f32 + 0.5) * spacing;
                let top = feet - size * 0.5 - 71. * time;
                let opacity = ((1. - time / 0.72) * 255.) as u8;
                let d = bell(time / 0.73) * size * 0.82;
                if d > 1. {
                    p.image(rect(x - d / 2., feet - d * 0.9, d, d), &p.art.gestures[13]);
                }
                for j in 0..9 {
                    let theta = j as f32 * 2.4;
                    let z = theta.sin() * 95. * time;
                    let h = theta.cos() * time * 84. + 150. * time * time;
                    p.wash(
                        rect(x + z, top + h, 3.5, 3.5),
                        if j % 2 == 0 { GOLD } else { TEXT },
                        opacity,
                    );
                }
                if lane < 2 {
                    p.wash(rect(x - 2., top - 8., 4., 15.), TEXT, opacity);
                    p.wash(rect(x - 6., top - 4., 12., 4.), TEXT, opacity);
                }
            }
            if s == 0 && lane == 1 && beat.last.is_some_and(|r| r.rallied || r.restored != [0; 3]) {
                let k = bell(time / 0.73) * size * 1.7;
                if k > 2. {
                    p.image(rect(base - k / 2., feet - k, k, k), &p.art.gestures[15]);
                }
            }
        }
    }
}
#[derive(Clone, Copy)]
struct LinePos {
    center: f32,
    feet: f32,
    lane: usize,
    r: Rect,
}
