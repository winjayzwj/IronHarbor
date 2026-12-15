//! Selection and camera state never enter the simulation. Commands carry stable
//! unit IDs, not fragile vector indexes or a set of screen coordinates.
use crate::{
    camera::Camera,
    draw::*,
    ui::{Action, Harbor, Tab},
};
use iron_harbor::{field::*, game::*, terrain::*, world::*};
use std::time::Instant;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Move,
    Advance,
    Raid,
    Collect,
}
impl Aim {
    pub fn help(self) -> &'static str {
        match self {
            Self::Move => "选择落点  ·  途中不停留",
            Self::Advance => "选择落点  ·  遇敌交战",
            Self::Raid => "点选敌方据点  ·  掠夺后回营",
            Self::Collect => "点选中立或己方资源点",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Actor(u32),
    All,
    Slice(u8),
    Class(usize),
    Group(u8),
    Aim(Aim),
    Stop,
    Home,
    Center,
    Track,
    Threat,
    Repair,
    Rebuild,
    Skill(usize),
    Clear,
    Deck,
}
use Control::*;
#[derive(Debug, Clone, Copy)]
enum Pointer {
    Box {
        start: Point,
        shift: bool,
        twice: bool,
        hit: Option<Action>,
    },
    Pan(Point, Point),
}
#[derive(Default)]
pub struct Orders {
    pub pick: Vec<u32>,
    pub aim: Option<crate::command::Aim>,
    pub tracking: bool,
    pub ping: Option<(Point, Instant, bool)>,
    pointer: Option<Pointer>,
    pub last_cue: u64,
}
fn selection(a: Point, b: Point) -> Rect {
    rect(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}
impl Orders {
    pub fn select(&mut self, mut ids: Vec<u32>) {
        ids.sort_unstable();
        ids.dedup();
        self.pick = ids;
        self.aim = None;
        self.tracking = false;
    }
    pub fn clear(&mut self) {
        self.select(vec![]);
    }
    pub fn chosen(&self, id: u32) -> bool {
        self.pick.binary_search(&id).is_ok()
    }
    pub fn dragging(&self) -> bool {
        self.pointer.is_some()
    }
    pub fn marquee(&self, p: Point) -> Option<Rect> {
        if let Some(Pointer::Box { start, .. }) = self.pointer
            && distance(start, p) > 4.
        {
            Some(selection(start, p))
        } else {
            None
        }
    }
    pub fn cancel_pointer(&mut self) {
        self.pointer = None;
    }
    pub fn pan(&mut self, start: Point, from: Point) {
        self.pointer = Some(Pointer::Pan(start, from));
        self.tracking = false;
    }
    pub fn animated(&self) -> bool {
        self.ping
            .is_some_and(|(_, t, _)| t.elapsed().as_secs_f32() < 0.78)
    }
}
fn actor_screen(l: Layout, cam: &Camera, u: &Unit, blend: f32) -> Point {
    let (x, y) = cam.screen(l, u.loc(blend));
    (
        x,
        y - if cam.overview || cam.zoom < 0.49 {
            0.
        } else {
            13. * cam.unit(l)
        },
    )
}
fn in_box(w: &War, l: Layout, cam: &Camera, blend: f32, start: Point, end: Point) -> Vec<u32> {
    let area = selection(start, end);
    w.units
        .iter()
        .filter(|u| {
            let center = actor_screen(l, cam, u, blend);
            !u.red && l.map.has(center) && area.has(center)
        })
        .map(|u| u.id)
        .collect()
}
fn destination(l: Layout, cam: &Camera, pt: Point, hit: Option<Action>) -> Point {
    if hit == Some(Action::Radar) {
        let r = Camera::radar(l);
        (
            ((pt.0 - r.x) * WIDTH / r.w).clamp(0., WIDTH - 1.),
            ((pt.1 - r.y) * HEIGHT / r.h).clamp(0., HEIGHT - 1.),
        )
    } else {
        cam.world(l, pt)
    }
}
impl Orders {
    pub(crate) fn order_at(
        &self,
        g: &Game,
        world: Point,
        hit: Option<Action>,
    ) -> Result<Duty, &'static str> {
        let w = g.field.as_ref().ok_or("没有活动战区")?;
        if self.pick.is_empty() {
            return Err("左键框选部队后，右键下令");
        }
        let c = cell(world);
        let site = if let Some(Action::Select(i)) = hit {
            Some(i)
        } else if matches!(hit, Some(Action::Building(_))) {
            Some(HOME)
        } else {
            g.terrain()
                .spots
                .iter()
                .position(|&s| distance(center(s), world) < 34.)
        };
        let hostile = if let Some(Action::Direct(Actor(id))) = hit {
            w.get(id).filter(|v| v.red).map(|u| u.id)
        } else {
            None
        };
        Ok(match (self.aim, site, hostile) {
            (Some(Aim::Raid), Some(i), _) => Duty::Raid(i),
            (Some(Aim::Collect), Some(i), _) => Duty::Collect(i),
            (Some(Aim::Raid | Aim::Collect), None, _) => return Err("请点击据点建筑或名称"),
            (Some(Aim::Move), _, _) => Duty::Move(c),
            (Some(Aim::Advance), Some(i), _) if i != HOME && !g.owns(i) => Duty::Take(i),
            (Some(Aim::Advance), _, _) => Duty::Charge(c),
            (_, _, Some(id)) => Duty::Hunt(id),
            (_, Some(HOME), _) => Duty::Home,
            (_, Some(i), _)
                if self
                    .pick
                    .iter()
                    .all(|&id| w.get(id).is_some_and(|u| u.kind == 2)) =>
            {
                Duty::Collect(i)
            }
            (_, Some(i), _) if g.owns(i) => Duty::Charge(g.terrain().spots[i]),
            (_, Some(i), _) => Duty::Take(i),
            _ => Duty::Move(c),
        })
    }
}
#[derive(Default)]
pub struct Situation {
    hot: bool,
    siege: bool,
    down: bool,
    shot: u64,
    losses: u32,
    gate: u32,
}
impl Harbor {
    pub fn war(&self) -> &War {
        self.game().field.as_ref().expect("active battlefield")
    }
    pub fn field_state(&self) -> Situation {
        let w = self.war();
        Situation {
            hot: w.hot(),
            siege: w.attacking(),
            down: w.defeated,
            shot: w.shots.last().map_or(0, |s| s.at),
            losses: w.stats.lost.iter().sum(),
            gate: w.hq_damage,
        }
    }
    pub fn field_feedback(&mut self, before: Situation) {
        let after = self.field_state();
        let w = self.book.game.field.as_ref().unwrap();
        let t = w.step;
        self.orders
            .pick
            .retain(|&id| w.get(id).is_some_and(|u| !u.red));
        if self.orders.pick.is_empty() {
            self.orders.tracking = false;
            self.orders.aim = None;
        }
        if after.down && !before.down {
            self.book.paused = true;
            self.orders.clear();
            self.open(Tab::Map);
            self.select(HOME);
            self.center_on(HOME);
            self.cue(4);
        } else if after.siege && !before.siege || after.hot && !before.hot {
            self.book.speed = 0;
            self.cue(if after.siege { 4 } else { 5 });
        } else if after.gate > before.gate && t >= self.orders.last_cue + 6 {
            self.orders.last_cue = t;
            self.cue(14);
        } else if after.losses > before.losses {
            self.cue(11);
        } else if self.tab == Tab::Map
            && after.shot > before.shot
            && t >= self.orders.last_cue + 4
            && !self.book.reduced
        {
            let see = self
                .war()
                .shots
                .iter()
                .any(|s| self.layout.map.has(self.project(point(s.to))));
            if see {
                self.orders.last_cue = t;
                self.cue(12 + (t % 2) as usize);
            }
        }
    }
    pub fn field_blend(&self) -> f32 {
        if self.book.paused || self.book.reduced {
            1.
        } else {
            (self.fraction * HZ as f64).fract() as f32
        }
    }
    pub fn actor_center(&self, u: &Unit) -> Point {
        actor_screen(self.layout, &self.cam, u, self.field_blend())
    }
    pub fn field_panel_active(&self) -> bool {
        self.tab == Tab::Map && (self.plan.dest == HOME || !self.orders.pick.is_empty())
    }
    pub fn begin_pointer(&mut self, pt: Point, shift: bool, alt: bool, clicks: usize) -> bool {
        if !self.layout.map.has(pt) || self.war().defeated {
            return false;
        }
        if alt {
            self.orders.pan(pt, self.cam.center);
            return true;
        }
        let hit = self.hit(pt);
        if !matches!(
            hit,
            None | Some(Action::Direct(Actor(_)) | Action::Building(_) | Action::Select(_))
        ) {
            return false;
        }
        self.orders.tracking = false;
        self.orders.pointer = Some(Pointer::Box {
            start: pt,
            shift,
            twice: clicks >= 2,
            hit,
        });
        true
    }
    pub fn move_pointer(&mut self, pt: Point) {
        if let Some(Pointer::Pan(start, from)) = self.orders.pointer {
            let s = self.cam.unit(self.layout);
            self.cam.focus(
                self.layout,
                (from.0 + (start.0 - pt.0) / s, from.1 + (start.1 - pt.1) / s),
            );
            self.hover = None;
        }
    }
    pub fn finish_pointer(&mut self, pt: Point) {
        let Some(Pointer::Box {
            start,
            shift,
            twice,
            hit,
        }) = self.orders.pointer.take()
        else {
            return;
        };
        if self.tab != Tab::Map || self.war().defeated {
            return;
        }
        if distance(start, pt) > 4. {
            let add = in_box(
                self.war(),
                self.layout,
                &self.cam,
                self.field_blend(),
                start,
                pt,
            );
            let mut ids = if shift {
                self.orders.pick.clone()
            } else {
                vec![]
            };
            ids.extend(add);
            self.orders.select(ids);
            if !self.orders.pick.is_empty() {
                self.cue(0);
            }
            if self.probe_active() {
                eprintln!("FIELD box selected={}", self.orders.pick.len());
            }
            return;
        }
        if self.orders.aim.is_some() {
            self.right_order(pt, shift);
            return;
        }
        match hit {
            Some(Action::Direct(Actor(id))) => {
                let Some(unit) = self.war().get(id) else {
                    return;
                };
                if unit.red {
                    if self.orders.pick.is_empty() {
                        let desc = format!(
                            "敌方{}  ·  {}  ·  生命 {}",
                            UNITS[unit.kind],
                            unit.duty.name(),
                            unit.hp.div_ceil(100)
                        );
                        self.note(desc);
                    } else {
                        self.issue(Duty::Hunt(id), point(unit.pos));
                    }
                    return;
                }
                let mut pick = if shift {
                    self.orders.pick.clone()
                } else {
                    vec![]
                };
                if twice {
                    let k = unit.kind;
                    pick.extend(
                        self.war()
                            .units
                            .iter()
                            .filter(|u| {
                                !u.red && u.kind == k && self.layout.map.has(self.actor_center(u))
                            })
                            .map(|v| v.id),
                    );
                } else if shift && pick.contains(&id) {
                    pick.retain(|&i| i != id);
                } else {
                    pick.push(id);
                }
                self.orders.select(pick);
                self.cue(0);
            }
            Some(a) => self.perform(a, shift),
            None => {
                self.orders.clear();
                if self.cam.overview {
                    let pos = self.cam.world(self.layout, pt);
                    self.cam.focus(self.layout, pos);
                }
            }
        }
    }
    pub fn right_order(&mut self, pt: Point, shift: bool) {
        if self.tab != Tab::Map || self.war().defeated {
            return;
        }
        if self.probe_active() {
            eprintln!("FIELD right {:?} shift={shift}", self.hit(pt));
        }
        let hit = self.hit(pt);
        let world = destination(self.layout, &self.cam, pt, hit);
        let task = match self.orders.order_at(self.game(), world, hit) {
            Ok(duty) => duty,
            Err(why) => {
                self.note(why);
                return;
            }
        };
        let append = shift && matches!(task, Duty::Move(_) | Duty::Charge(_));
        self.command_units(task, world, append);
    }
    fn issue(&mut self, duty: Duty, where_to: Point) {
        self.command_units(duty, where_to, false);
    }
    fn command_units(&mut self, duty: Duty, where_to: Point, append: bool) {
        let result = if append {
            self.book.game.append_move(&self.orders.pick, duty)
        } else {
            self.book.game.command(&self.orders.pick, duty)
        };
        match result {
            Ok(n) => {
                self.orders.aim = None;
                let spot = match duty {
                    Duty::Move(c) | Duty::Charge(c) => self
                        .game()
                        .terrain()
                        .landing(c)
                        .map(center)
                        .unwrap_or(where_to),
                    _ => duty
                        .site()
                        .map(|i| self.game().road(i).at())
                        .unwrap_or(where_to),
                };
                self.orders.ping = Some((
                    spot,
                    Instant::now(),
                    matches!(duty, Duty::Hunt(_) | Duty::Raid(_) | Duty::Take(_)),
                ));
                if self.probe_active() {
                    eprintln!("FIELD duty={duty:?} units={n}");
                }
                self.cue(15);
                if !append && self.book.paused {
                    self.note(format!("已布置{}   ·   空格继续", duty.name()));
                }
                if append {
                    self.note("已加入行进路线");
                }
                self.persist();
            }
            Err(msg) => {
                self.note(msg);
                self.cue(4);
            }
        }
    }
    fn picked_center(&self) -> Option<Point> {
        let mut n = 0.;
        let mut sum = (0., 0.);
        for u in &self.war().units {
            if self.orders.chosen(u.id) {
                let (x, y) = u.loc(self.field_blend());
                sum.0 += x;
                sum.1 += y;
                n += 1.;
            }
        }
        if n == 0. {
            None
        } else {
            Some((sum.0 / n, sum.1 / n))
        }
    }
    pub fn track_army(&mut self) {
        if self.tab == Tab::Map
            && self.orders.tracking
            && !self.cam.overview
            && let Some(at) = self.picked_center()
        {
            self.cam.focus(self.layout, at);
        }
    }

    pub fn control(&mut self, control: Control, shift: bool) -> Result<(), String> {
        match control {
            Actor(id) => {
                if self.war().get(id).is_some_and(|u| !u.red) {
                    self.orders.select(vec![id]);
                }
            }
            Slice(section) => {
                let ids = self
                    .war()
                    .units
                    .iter()
                    .filter(|u| section_of(u) == section)
                    .map(|u| u.id)
                    .collect::<Vec<_>>();
                let Some(&id) = ids.first() else {
                    return Err("此编队已离开".into());
                };
                let unit = self.war().get(id).unwrap();
                let enemy = unit.red;
                let at = point(unit.pos);
                self.open(Tab::Map);
                self.select(HOME);
                if enemy {
                    self.orders.clear();
                } else {
                    self.orders.select(ids);
                }
                self.cam.focus(self.layout, at);
            }
            All | Class(_) => {
                let mut ids = if shift {
                    self.orders.pick.clone()
                } else {
                    vec![]
                };
                ids.extend(
                    self.war()
                        .units
                        .iter()
                        .filter(|u| {
                            !u.red
                                && match control {
                                    Class(k) => u.kind == k,
                                    _ => true,
                                }
                        })
                        .map(|u| u.id),
                );
                if ids.is_empty() {
                    return Err("暂无此类部队，请在军营整备".into());
                }
                self.orders.select(ids);
            }
            Clear => {
                self.orders.clear();
                self.select(HOME);
            }
            Deck => {
                self.orders.clear();
                self.open(Tab::Map);
                self.select(HOME);
            }
            Group(group) => {
                let ids = self
                    .war()
                    .units
                    .iter()
                    .filter(|u| !u.red && u.group == group)
                    .map(|u| u.id)
                    .collect::<Vec<_>>();
                if shift || ids.is_empty() {
                    let n = self.book.game.make_group(&self.orders.pick, group)?;
                    self.note(format!("{group} 队已编入 {n} 个单位"));
                    self.persist();
                } else {
                    self.orders.select(ids);
                    if let Some(at) = self.picked_center() {
                        self.cam.focus(self.layout, at);
                    }
                }
            }
            Aim(mode) => {
                if self.orders.pick.is_empty() {
                    return Err("请先框选部队".into());
                }
                self.orders.aim = if self.orders.aim == Some(mode) {
                    None
                } else {
                    Some(mode)
                };
            }
            Stop | Home => {
                let order = if control == Home {
                    Duty::Home
                } else {
                    Duty::Hold
                };
                let pos = if control == Home {
                    center(CAMP[0])
                } else {
                    self.picked_center().unwrap_or(DEFAULT_VIEW)
                };
                self.issue(order, pos);
            }
            Center | Track => {
                if let Some(c) = self.picked_center() {
                    self.cam.focus(self.layout, c);
                    self.orders.tracking = control == Track && !self.orders.tracking;
                } else {
                    self.center_on(HOME);
                }
            }
            Threat => {
                let target = self.war().threat().map(|u| point(u.pos));
                self.open(Tab::Map);
                self.orders.tracking = false;
                if let Some(pt) = target {
                    self.cam.focus(self.layout, pt);
                } else if !self.game().owns(FORT) {
                    let i = (1..COUNT)
                        .filter(|&i| self.game().places[i].side == Side::Red)
                        .min_by_key(|&i| d2(at(CAMP[0]), at(self.game().terrain().spots[i])))
                        .unwrap_or(FORT);
                    self.cam.focus(self.layout, self.game().road(i).at());
                    self.note(format!("最近敌营  ·  {}", SITES[i].name));
                } else {
                    self.note("北境已平定");
                }
            }
            Skill(k) => {
                self.book.game.field_skill(k)?;
                self.cue(9);
                self.persist();
            }
            Repair => {
                self.book.game.repair_gate()?;
                self.cue(2);
                self.persist();
            }
            Rebuild => {
                self.book.game.regroup_harbor()?;
                self.book.paused = false;
                self.book.speed = 0;
                self.open(Tab::Map);
                self.select(HOME);
                self.center_on(HOME);
                self.persist();
            }
        }
        Ok(())
    }
    pub fn field_key(&mut self, k: &str, shift: bool, control: bool) -> bool {
        if self.war().defeated {
            if matches!(k, "enter" | "return") {
                self.perform(Action::Direct(Rebuild), false);
            }
            return true;
        }
        let cmd = match k {
            "q" => All,
            "c" => Center,
            "j" => Home,
            "k" => Stop,
            "y" => Threat,
            "p" => Track,
            "u" => Aim(Aim::Advance),
            "i" if !self.orders.pick.is_empty() => Aim(Aim::Collect),
            "escape" if self.orders.aim.is_some() => {
                self.orders.aim = None;
                return true;
            }
            "escape" if !self.orders.pick.is_empty() => Clear,
            "1" | "2" | "3" | "4"
                if control
                    || shift
                    || self
                        .war()
                        .units
                        .iter()
                        .any(|u| u.group == k.as_bytes()[0] - b'0') =>
            {
                Group(k.as_bytes()[0] - b'0')
            }
            "f1" | "f2" | "f3" | "f4" => Group(k.as_bytes()[1] - b'0'),
            "enter" | "return" if self.keyboard.is_none() && self.field_panel_active() => {
                return true;
            }
            _ => return false,
        };
        self.perform(Action::Direct(cmd), shift || control);
        true
    }
}

pub fn section_of(u: &Unit) -> u8 {
    if u.red {
        return match u.duty {
            Duty::Assault => 3,
            Duty::Retreat(_) => 5,
            _ => 4,
        };
    }
    if u.at_base() {
        0
    } else if matches!(u.duty, Duty::Home | Duty::Collect(_)) {
        2
    } else {
        1
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn box_select_eight_then_right_click_and_move_only_the_chosen_units() {
        let l = Layout::from_window(960., 640.);
        let mut g = Game::with_seed(false, false, 731097);
        g.enter_field();
        let mut cam = Camera::default();
        cam.focus(l, center(CAMP[0]));
        let screen = |(x, y): Point| (x / l.scale, y / l.scale);
        let mut cmd = Orders::default();
        let w = g.field.as_ref().unwrap();
        let (from, end) = (screen((281., 362.)), screen((426., 391.)));
        let ids = in_box(w, l, &cam, 1., from, end);
        assert_eq!(ids, (1u32..=8).collect::<Vec<_>>());
        assert_eq!(ids, in_box(w, l, &cam, 1., end, from));
        let initial = w.units.iter().map(|u| u.pos).collect::<Vec<_>>();
        cmd.select(ids);
        let goal = destination(l, &cam, screen((198., 167.)), None);
        let action = cmd.order_at(&g, goal, None).unwrap();
        assert_eq!(action, Duty::Move(cell(goal)));
        g.command(&cmd.pick, action).unwrap();
        assert_eq!(g.stationed, [8, 8, 5]);
        g.advance(5, false);
        let w = g.field.as_ref().unwrap();
        for (u, start) in w.units.iter().zip(initial) {
            if cmd.chosen(u.id) {
                assert!(d2(u.pos, at(cell(goal))) < d2(start, at(cell(goal))));
            } else {
                assert_eq!(u.pos, start);
            }
        }
        assert!(g.validate());
    }
    #[test]
    fn map_and_radar_orders_respect_zoom_origin_hits_and_group_members() {
        let mut g = Game::with_seed(false, false, 731097);
        g.enter_field();
        g.advance(9, false);
        let mut cmd = Orders::default();
        for (width, height) in [(960., 640.), (1440., 900.), (2048., 1440.), (2880., 1200.)] {
            let l = Layout::from_window(width, height);
            for zoom in [0.45, 0.85, 1.3, 2.4] {
                let mut cam = Camera {
                    zoom,
                    ..Camera::default()
                };
                cam.focus(l, center(CAMP[0]));
                let w = g.field.as_ref().unwrap();
                let ids = in_box(w, l, &cam, 1., (l.map.w, l.map.y + l.map.h), (0., l.top));
                assert!(ids.len() >= 8);
                assert!(ids.iter().all(|&i| !w.get(i).unwrap().red));
                cmd.select(ids);
                let enemy = w.threat().unwrap();
                assert_eq!(
                    cmd.order_at(&g, point(enemy.pos), Some(Action::Direct(Actor(enemy.id)))),
                    Ok(Duty::Hunt(enemy.id))
                );
                let pos = center(g.terrain().spots[MILL]);
                let radar = Camera::radar(l);
                let pt = (
                    radar.x + pos.0 * radar.w / WIDTH,
                    radar.y + pos.1 * radar.h / HEIGHT,
                );
                assert!(distance(destination(l, &cam, pt, Some(Action::Radar)), pos) < 0.01);
                assert_eq!(
                    cmd.order_at(&g, pos, Some(Action::Select(MILL))),
                    Ok(Duty::Take(MILL))
                );
                assert_eq!(
                    cmd.order_at(&g, DEFAULT_VIEW, Some(Action::Building(2))),
                    Ok(Duty::Home)
                );
                cmd.aim = Some(Aim::Raid);
                assert_eq!(
                    cmd.order_at(&g, pos, Some(Action::Select(12))),
                    Ok(Duty::Raid(12))
                );
                cmd.aim = Some(Aim::Collect);
                assert_eq!(cmd.order_at(&g, pos, None), Ok(Duty::Collect(MILL)));
                cmd.aim = Some(Aim::Advance);
                assert_eq!(
                    cmd.order_at(&g, center((49, 76)), None),
                    Ok(Duty::Charge((49, 76)))
                );
            }
        }
    }
}
