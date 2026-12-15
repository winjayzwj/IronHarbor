use crate::{
    arena::Arena, audio::Sound, camera::Camera, chart::Chart, draw::*, landscape::Landscape,
};
use gpui::{
    Context, CursorStyle, FocusHandle, IntoElement, KeyDownEvent, KeyUpEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Render, ScrollWheelEvent, Timer, Window, canvas,
    div, prelude::*, px,
};
use iron_harbor::sea::{PORTS_N, Passage, overseas, place_name, sea_id};
use iron_harbor::terrain::{DEFAULT_VIEW, cell};
use iron_harbor::{
    game::*,
    save::{Book, Writer, directory},
    world::*,
};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Map,
    Build,
    Army,
    Tech,
    Orders,
    Mail,
    Campaign,
    Settings,
    Help,
    Victory,
    Officers,
    Confirm,
    Resources,
    Intel,
    Combat,
    Atlas,
    Shipyard,
    Drills,
    Frontline,
}
pub const NAV: [Tab; 7] = [
    Tab::Map,
    Tab::Build,
    Tab::Army,
    Tab::Tech,
    Tab::Orders,
    Tab::Mail,
    Tab::Atlas,
];
impl Tab {
    pub fn title(self) -> &'static str {
        match self {
            Self::Map => "战区地图",
            Self::Build => "基地建设",
            Self::Army => "军营整备",
            Self::Tech => "科技研究",
            Self::Orders => "行军队列",
            Self::Frontline => "前线态势",
            Self::Mail => "战地电报",
            Self::Settings => "游戏设置",
            Self::Help => "指挥手册",
            Self::Campaign => "海湾战役",
            Self::Victory => "海湾归航",
            Self::Officers => "选择指挥官",
            Self::Confirm => "确认出征",
            Self::Resources => "港口仓库",
            Self::Intel => "据点情报",
            Self::Combat => "战斗指挥",
            Self::Drills => "指挥演习",
            Self::Atlas => "世界地图",
            Self::Shipyard => "远洋船坞",
        }
    }
    pub fn icon(self) -> usize {
        match self {
            Self::Campaign | Self::Victory => 15,
            Self::Settings => 5,
            Self::Help | Self::Intel => 14,
            Self::Officers => 7,
            Self::Confirm | Self::Combat | Self::Drills | Self::Frontline => 12,
            Self::Resources => 1,
            Self::Atlas | Self::Shipyard => 12,
            _ => ICONS[NAV.iter().position(|&t| t == self).unwrap_or_default()],
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Action {
    Open(Tab),
    Direct(crate::command::Control),
    Close,
    Backdrop,
    Surface,
    Building(usize),
    Relocate,
    Place,
    Radar,
    Overview,
    EdgePan,
    ToggleRadar,
    Select(usize),
    Mode(Order),
    Span(usize),
    Adjust(usize, i32),
    MaxUnit(usize),
    Officer(usize),
    Auto,
    Send,
    Accept,
    Recall(u64),
    Start(usize),
    Amount(i32),
    Train(usize),
    Turn(i32),
    Speed,
    Pause,
    Target,
    Zoom(i32),
    ResetMap,
    Labels,
    Reduced,
    Audio,
    Save,
    Slot(usize),
    Difficulty,
    Scenario,
    Jump(usize),
    Objective,
    FindEnemy,
    Watch(u64),
    Tactic(Option<iron_harbor::combat::Move>),
    Rally,
    PullBack,
    FightSpeed,
    Replay,
    Verdict,
    FocusRound(usize),
    ShowLedger,
    HideBattle,
    NextBattle,
    Special,
    Lesson(usize),
    Instructor(usize),
    BeginDrill(bool),
    StepRound,
    Port(usize),
    ChartZoom(i32),
    ChartReset,
    Fit(usize),
    Passage(u64, Passage),
}

#[derive(Default)]
pub struct Probe {
    scene: Option<Tab>,
    previous: Option<Instant>,
    frames: Vec<f64>,
    paint: Vec<f64>,
}
impl Probe {
    fn sample(&mut self, at: Instant, active: bool, scene: Tab) {
        if self.scene != Some(scene) {
            self.previous = None;
            self.frames.clear();
            self.paint.clear();
            self.scene = Some(scene);
        }
        if !active {
            self.previous = None;
            self.frames.clear();
            self.paint.clear();
            return;
        }
        if let Some(prev) = self.previous {
            self.frames
                .push(at.duration_since(prev).as_secs_f64() * 1000.);
            self.paint.push(at.elapsed().as_secs_f64() * 1000.);
        }
        self.previous = Some(at);
        if self.frames.len() >= 240 {
            self.frames.sort_by(f64::total_cmp);
            self.paint.sort_by(f64::total_cmp);
            let mean = self.frames.iter().sum::<f64>() / self.frames.len() as f64;
            eprintln!(
                "PROFILE scene={scene:?} frames={} avg_fps={:.1} interval_ms p50={:.2} p95={:.2} p99={:.2} max={:.2} draw_cpu_ms p50={:.3} p95={:.3} p99={:.3}",
                self.frames.len(),
                1000. / mean,
                self.frames[120],
                self.frames[228],
                self.frames[237],
                self.frames[239],
                self.paint[120],
                self.paint[228],
                self.paint[237]
            );
            self.frames.clear();
            self.paint.clear();
        }
    }
}
pub struct Harbor {
    pub book: Book,
    pub art: Art,
    pub plan: Plan,
    pub tab: Tab,
    pub arena: Arena,
    pub orders: crate::command::Orders,
    pub course: usize,
    pub instructor: usize,
    pub building: usize,
    pub page: usize,
    pub amount: u32,
    pub new_hard: bool,
    pub new_winter: bool,
    pub layout: Layout,
    pub cam: Camera,
    pub chart: Chart,
    pub ground: Landscape,
    pub incoming: Option<(u32, usize, usize, iron_harbor::terrain::Route)>,
    pub relocating: bool,
    pub cursor: Point,
    pub radar_visible: bool,
    pub edges: bool,
    edge: Point,
    keys: [bool; 4],
    pan_at: Instant,
    pub labels: bool,
    pub keyboard: Option<Action>,
    pub toast: Option<(String, Instant)>,
    pub save_error: Option<String>,
    pub saved: bool,
    pub epoch: Instant,
    pub fraction: f64,
    pub wall: f32,
    pub hover: Option<Action>,
    pub down: Option<Action>,
    front: bool,
    writer: Option<Writer>,
    last_save: Instant,
    tick_at: Instant,
    focus: FocusHandle,
    hits: RefCell<Vec<Hit>>,
    drag: Option<(Point, Point)>,
    dragged: bool,
    scroll_sum: f32,
    probe: Option<RefCell<Probe>>,
    #[cfg(target_os = "windows")]
    verify_frame: bool,
    sound: Sound,
}
fn layout(window: &Window) -> Layout {
    let v = window.viewport_size();
    Layout::from_window(v.width.into(), v.height.into())
}

impl Harbor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window);
        let epoch = Instant::now();
        let (writer, mut book, msg, error) = match Writer::open(directory()) {
            Ok((w, b, msg)) => (Some(w), b, msg, None),
            Err(e) => {
                eprintln!("Save disabled: {e}");
                (None, Book::default(), None, Some(e))
            }
        };
        if book.game.field.is_none() {
            book.speed = 0;
            book.view = HOME;
            book.game.enter_field();
        }
        let plan = book
            .game
            .recommend(MILL, book.game.orders(MILL)[0], 0, None);
        // Keep background simulations on wall time without running a display loop.
        cx.spawn_in(window, async move |weak, cx| {
            let mut delay = 160;
            loop {
                Timer::after(Duration::from_millis(delay)).await;
                let Ok(Ok(next)) = cx.update(|window, cx| {
                    weak.update(cx, |v, cx| {
                        let front = window.is_window_active();
                        // A macOS window can still be key after all its pixels have
                        // been covered and its display link has stopped. In that case
                        // keep production advancing without simulating invisible attacks.
                        let silent =
                            v.animating(front) && v.tick_at.elapsed() >= Duration::from_millis(500);
                        if !v.animating(front) || silent {
                            let previous = (
                                v.game().time,
                                v.arena
                                    .drill
                                    .as_ref()
                                    .map(|d| (d.battle.rounds.len(), d.paused)),
                                v.toast.is_some(),
                                v.saved,
                                v.save_error.is_some(),
                            );
                            if silent {
                                v.front = false;
                            }
                            v.tick();
                            if silent {
                                v.front = front;
                            }
                            let changed = previous
                                != (
                                    v.game().time,
                                    v.arena
                                        .drill
                                        .as_ref()
                                        .map(|d| (d.battle.rounds.len(), d.paused)),
                                    v.toast.is_some(),
                                    v.saved,
                                    v.save_error.is_some(),
                                );
                            let ambient = front
                                && matches!(v.tab, Tab::Map | Tab::Atlas)
                                && !v.book.reduced
                                && !v.book.paused;
                            if changed || ambient {
                                cx.notify();
                            }
                        }
                        if !front {
                            1000
                        } else if v.book.paused && v.toast.is_none() && v.saved {
                            750
                        } else if v.book.reduced || v.book.paused {
                            250
                        } else if v.book.game.marches.is_empty() {
                            160
                        } else {
                            100
                        }
                    })
                }) else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        cx.observe_window_activation(window, |s, w, cx| {
            if s.probe.is_some() {
                eprintln!("active={}", w.is_window_active());
            }
            s.tick();
            s.front = w.is_window_active();
            if !s.front {
                s.orders.aim = None;
                s.drag = None;
                s.down = None;
                s.dragged = false;
                s.hover = None;
                s.keys = [false; 4];
                s.orders.cancel_pointer();
                s.edge = (0., 0.);
            }
            cx.notify();
        })
        .detach();
        cx.on_app_quit(|v, _| {
            v.finish();
            async {}
        })
        .detach();
        cx.on_release(|v, _| v.finish()).detach();
        // Only CPU image work runs on the worker. Loading the selected season in
        // the paint closure used to block the first visible frame for a full decode.
        let (ground, art) = std::thread::scope(|scope| {
            let winter = book.game.winter;
            let terrain = book.game.terrain();
            let landscape = scope.spawn(move || Landscape::bake(terrain, winter));
            let art = Art::load();
            art.scene(winter);
            (landscape.join().expect("生成战区地表"), art)
        });
        if std::env::var_os("IRON_HARBOR_PROFILE").is_some() {
            eprintln!(
                "ASSETS_READY ms={:.1}",
                epoch.elapsed().as_secs_f64() * 1000.
            );
        }
        let mut s = Self {
            plan,
            book,
            writer,
            front: window.is_window_active(),
            art,
            tab: Tab::Map,
            arena: Arena::default(),
            orders: Default::default(),
            course: 0,
            instructor: 0,
            building: 0,
            page: 0,
            amount: 5,
            new_hard: false,
            new_winter: true,
            layout: layout(window),
            cam: Camera::default(),
            chart: Chart::default(),
            ground,
            incoming: None,
            relocating: false,
            cursor: (-20., -20.),
            radar_visible: true,
            edges: false,
            edge: (0., 0.),
            keys: [false; 4],
            pan_at: epoch,
            labels: true,
            keyboard: None,
            toast: None,
            save_error: error,
            saved: false,
            epoch,
            fraction: 0.,
            wall: 0.,
            hover: None,
            down: None,
            last_save: epoch,
            tick_at: epoch,
            focus,
            hits: RefCell::new(Vec::with_capacity(80)),
            drag: None,
            dragged: false,
            scroll_sum: 0.,
            probe: std::env::var_os("IRON_HARBOR_PROFILE").map(|_| RefCell::new(Probe::default())),
            #[cfg(target_os = "windows")]
            verify_frame: std::env::var_os("IRON_HARBOR_SAVE_DIR").is_some()
                && std::env::args_os().any(|v| v == "--verify-window"),
            sound: Sound::new(),
        };
        s.new_winter = !s.game().winter;
        let saved_dest = s.book.view;
        s.select(saved_dest);
        if overseas(saved_dest) {
            s.open(Tab::Atlas);
        } else if saved_dest != MILL {
            s.center_on(saved_dest);
        }
        if let Some(b) = s.game().front.live.iter().find(|b| overseas(b.site)) {
            s.watch(b.id);
        }
        if s.probe.is_some()
            && std::env::var_os("IRON_HARBOR_PROFILE_FOLLOW").is_some()
            && s.tab == Tab::Map
        {
            let ids = s
                .war()
                .units
                .iter()
                .filter(|u| !u.red)
                .map(|u| u.id)
                .collect();
            s.orders.select(ids);
            s.orders.tracking = true;
            eprintln!("PROFILE following {} units", s.orders.pick.len());
        }
        if let Some(m) = msg {
            s.note(m);
        }
        s
    }
    pub fn probe_active(&self) -> bool {
        self.probe.is_some()
    }
    pub fn game(&self) -> &Game {
        &self.book.game
    }
    pub fn time(&self) -> f64 {
        self.game().time as f64 + self.fraction
    }
    pub fn motion(&self) -> f32 {
        if self.book.reduced || self.book.paused {
            0.
        } else {
            self.wall
        }
    }
    fn animating(&self, front: bool) -> bool {
        front
            && (self.panning()
                || self.arena_animating()
                || self.tab == Tab::Map && self.orders.animated()
                || (self.map_mode()
                    && !self.book.paused
                    && !self.book.reduced
                    && self.game().field.as_ref().is_some_and(|w| w.moving()))
                || (!self.book.paused
                    && !self.book.reduced
                    && (self.map_mode() || self.tab == Tab::Atlas)
                    && (self.game().threat.is_some() && self.map_mode()
                        || self.game().marches.iter().any(|m| {
                            m.leg != Leg::Work && overseas(m.plan.dest) == (self.tab == Tab::Atlas)
                        }))))
    }
    pub(crate) fn note(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now() + Duration::from_millis(2950)));
    }
    pub(crate) fn persist(&mut self) {
        self.book.view = self.plan.dest;
        self.saved = false;
        self.last_save = Instant::now();
        if let Some(w) = &self.writer {
            w.request(&self.book);
        }
    }
    fn finish(&mut self) {
        self.book.view = self.plan.dest;
        if let Some(mut w) = self.writer.take() {
            w.request(&self.book);
            w.finish();
        }
    }
    fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.tick_at).as_secs_f64();
        self.tick_at = now;
        self.wall = now.duration_since(self.epoch).as_secs_f32();
        if self.toast.as_ref().is_some_and(|v| v.1 <= now) {
            self.toast = None;
        }
        if let Some(result) = self.writer.as_ref().and_then(|w| w.poll()) {
            self.save_error = result.err();
            self.saved = self.save_error.is_none();
            if self.saved
                && self
                    .toast
                    .as_ref()
                    .is_some_and(|(s, _)| s == "正在保存战役…")
            {
                self.note("战役已保存");
            }
        }
        if self.tab == Tab::Drills {
            return;
        }
        if self.tab == Tab::Combat && self.arena.drill.is_some() {
            if self.front {
                self.tick_drill(dt.min(1.));
            }
            return;
        }
        if self.tab == Tab::Combat && self.fight().is_none_or(|b| b.outcome.is_some()) {
            self.arena.replay_tick();
            return;
        }
        if self.book.paused
            || !self.book.started()
            || self.game().field.as_ref().is_some_and(|w| w.defeated)
        {
            return;
        }
        if matches!(self.tab, Tab::Settings | Tab::Help) {
            return;
        }
        let before_sub = (self.fraction * 10.) as u64;
        let offline = !self.front || dt > 6.;
        self.fraction += if offline {
            dt.min(28800.)
        } else {
            let pace = if self.tab == Tab::Combat {
                if self.arena.fast { 4 } else { 1 }
            } else {
                SPEEDS[self.book.speed]
            };
            dt * f64::from(pace)
        };
        let mut secs = self.fraction.floor() as u64;
        if !offline && self.tab != Tab::Combat {
            let boundary = self
                .game()
                .marches
                .iter()
                .filter(|m| m.leg == Leg::Out && m.plan.order.battle())
                .map(|m| m.until)
                .chain(self.game().threat.map(|t| t.due))
                .min();
            if let Some(boundary) = boundary {
                secs = secs.min(boundary.saturating_sub(self.game().time));
            }
        }
        if let Some(id) = self.arena.step_to
            && self.tab == Tab::Combat
            && let Some(b) = self.game().front.get(id)
        {
            secs = secs.min(b.next.saturating_sub(self.game().time));
        }
        let during_land = !offline && self.tab != Tab::Combat;
        let frames = (secs * 10 + (self.fraction.fract() * 10.) as u64).saturating_sub(before_sub);
        if secs == 0 && (!during_land || frames == 0) {
            return;
        }
        self.fraction = self.fraction.fract();
        let old = self.game().serial;
        let was_running = self
            .game()
            .marches
            .iter()
            .any(|m| m.plan.dest == self.plan.dest);
        let won = self.game().owns(FORT);
        let previous_rounds = self.fight().map(|b| b.rounds.len());
        let first_new_id = self
            .game()
            .front
            .live
            .iter()
            .map(|b| b.id)
            .collect::<Vec<_>>();
        let pre = self.field_state();
        if during_land {
            self.book.game.field_ticks(frames);
        } else {
            self.book.game.advance_isolated_battle(secs, offline);
        }
        self.field_feedback(pre);
        let just_started = self
            .game()
            .front
            .live
            .iter()
            .find(|b| overseas(b.site) && !first_new_id.contains(&b.id))
            .map(|b| b.id);
        if let Some(id) = just_started
            && self.tab != Tab::Combat
            && !offline
        {
            self.watch(id);
            self.cue(5);
        }
        if self.tab == Tab::Combat
            && previous_rounds.is_some()
            && previous_rounds != self.fight().map(|b| b.rounds.len())
        {
            if self.arena.step_to.take().is_some() {
                self.book.paused = self.fight().is_some_and(|b| b.outcome.is_none());
                self.fraction = 0.;
            }
            if self.fight().is_some() {
                self.arena.last_hit = Some(Instant::now());
                self.arena.confirm_exit = false;
                self.cue(self.round_sound());
            }
            self.persist();
        }
        if self.game().serial != old {
            if self.tab == Tab::Mail {
                self.book.game.read_to = self.game().serial;
            }
            if was_running
                && self
                    .game()
                    .marches
                    .iter()
                    .all(|m| m.plan.dest != self.plan.dest)
            {
                self.select(self.plan.dest);
            }
            if !won && self.game().owns(FORT) {
                self.book.paused = true;
                if self.tab == Tab::Combat {
                    self.arena.victory = true;
                } else {
                    self.open(Tab::Victory);
                }
                self.cue(3);
            } else if let Some(r) = self.game().reports.first() {
                let ch = r.channel;
                if matches!(self.tab, Tab::Map | Tab::Build | Tab::Atlas) {
                    self.note(r.title.clone());
                }
                if matches!(ch, Channel::Success | Channel::Warning | Channel::Battle) {
                    self.cue(if ch == Channel::Warning { 4 } else { 2 });
                }
            }
            if self.plan.dest != HOME
                && !self
                    .game()
                    .orders(self.plan.dest)
                    .contains(&self.plan.order)
            {
                self.select(self.plan.dest);
            }
            self.persist();
        } else if self.last_save.elapsed().as_secs() >= 15 {
            self.persist();
        }
    }
    pub(crate) fn cue(&mut self, n: usize) {
        if self.front && self.book.sound {
            self.sound.play(n);
        }
    }
    pub fn project(&self, pos: Point) -> Point {
        self.cam.screen(self.layout, pos)
    }
    pub fn map_mode(&self) -> bool {
        matches!(self.tab, Tab::Map | Tab::Build)
    }
    fn panning(&self) -> bool {
        self.map_mode()
            && !self.cam.overview
            && self.drag.is_none()
            && !self.orders.dragging()
            && self.down.is_none()
            && (self.keys.iter().any(|&k| k) || self.edge != (0., 0.))
    }
    fn update_camera(&mut self, w: &Window) {
        let dt = self.pan_at.elapsed().as_secs_f32().min(0.04);
        self.pan_at = Instant::now();
        if !w.is_window_hovered() {
            self.edge = (0., 0.);
        }
        if self.panning() {
            self.orders.tracking = false;
            let [up, left, down, right] = self.keys.map(|b| u8::from(b) as f32);
            let speed = dt * 700. / self.cam.zoom;
            let dx = (right - left + self.edge.0).clamp(-1., 1.);
            let dy = (down - up + self.edge.1).clamp(-1., 1.);
            self.cam.center.0 += dx * speed;
            self.cam.center.1 += dy * speed;
            self.hover = None;
        }
        self.track_army();
        self.cam.clamp(self.layout);
    }
    pub(crate) fn center_on(&mut self, dest: usize) {
        if overseas(dest) {
            self.chart.reveal(dest - COUNT, self.layout);
            return;
        }
        let point = self.game().road(dest).at();
        self.cam.focus(self.layout, point);
    }
    fn reset_map(&mut self) {
        self.orders.tracking = false;
        self.cam = Camera::default();
    }
    pub fn area_tab(&self) -> Tab {
        if overseas(self.plan.dest) {
            Tab::Atlas
        } else {
            Tab::Map
        }
    }
    pub(crate) fn open(&mut self, tab: Tab) {
        self.orders.cancel_pointer();
        self.orders.aim = None;
        if matches!(tab, Tab::Map | Tab::Build) && overseas(self.plan.dest) {
            self.select(self.chart.last_land);
        }
        if tab == Tab::Atlas && !overseas(self.plan.dest) {
            self.chart.last_land = self.plan.dest;
            let i = self
                .chart
                .last_port
                .unwrap_or_else(|| self.game().initial_port());
            self.select(sea_id(i));
        }
        if tab == Tab::Build && self.tab != Tab::Build {
            self.cam.focus(self.layout, DEFAULT_VIEW);
        }
        self.relocating = false;
        self.keys = [false; 4];
        self.edge = (0., 0.);
        self.tab = tab;
        self.page = if tab == Tab::Settings {
            self.book.current / 3
        } else {
            0
        };
        self.keyboard = None;
        self.hover = None;
        self.toast = None;
        self.scroll_sum = 0.;
        if tab == Tab::Mail {
            self.book.game.read_to = self.game().serial;
        }
    }
    pub(crate) fn select(&mut self, dest: usize) {
        if overseas(dest) {
            if !overseas(self.plan.dest) {
                self.chart.last_land = self.plan.dest;
            }
            self.chart.last_port = Some(dest - COUNT);
        }
        let mode = self
            .game()
            .orders(dest)
            .first()
            .copied()
            .unwrap_or(Order::Gather);
        self.plan = self.game().recommend(dest, mode, 0, None);
    }
    fn send(&mut self) -> Result<(), String> {
        let p = self.plan;
        self.book.game.dispatch(p)?;
        self.open(self.area_tab());
        self.select(p.dest);
        if self.game().land_plan(p) {
            let ids = self
                .game()
                .field
                .as_ref()
                .unwrap()
                .units
                .iter()
                .filter(|u| u.captain == Some(p.officer))
                .map(|u| u.id)
                .collect();
            self.orders.select(ids);
            self.orders.tracking = true;
            self.cam.overview = false;
        }
        self.note(format!(
            "{}率队出发   ·   {}",
            OFFICERS[p.officer],
            place_name(p.dest)
        ));
        self.cue(if overseas(p.dest) { 8 } else { 1 });
        Ok(())
    }
    pub fn page_count(&self) -> usize {
        match self.tab {
            Tab::Mail => self.game().reports.len().div_ceil(6).max(1),
            Tab::Help => 6,
            Tab::Settings => self.book.inactive.len() / 3,
            _ => 1,
        }
    }
    pub fn perform(&mut self, a: Action, shift: bool) {
        let view_at_press = self.tab;
        self.tick();
        if self.tab != view_at_press {
            return;
        }
        let was = self.book.game.serial;
        let practice = self.tab == Tab::Drills || self.arena.drill.is_some();
        if !matches!(
            a,
            Action::Send | Action::Accept | Action::Backdrop | Action::Audio | Action::Surface
        ) {
            self.cue(0);
        }
        let result = self.apply_action(a, shift);
        if let Err(e) = result {
            self.note(e);
            self.cue(4);
        }
        if practice && self.tab == Tab::Combat && !matches!(a, Action::Save) {
            return;
        }
        if was != self.game().serial
            || matches!(
                a,
                Action::Slot(_)
                    | Action::Save
                    | Action::Reduced
                    | Action::Audio
                    | Action::Pause
                    | Action::Speed
                    | Action::Tactic(_)
                    | Action::Rally
                    | Action::Special
                    | Action::Fit(_)
                    | Action::Passage(_, _)
                    | Action::PullBack
                    | Action::StepRound
                    | Action::FightSpeed
                    | Action::Open(Tab::Mail)
            )
        {
            self.persist();
        }
    }
    fn apply_action(&mut self, a: Action, shift: bool) -> Result<(), String> {
        use Action::*;
        match a {
            Direct(c) => self.control(c, shift)?,
            Lesson(i) => self.course = i,
            Instructor(i) => self.instructor = i,
            BeginDrill(step) => self.begin_drill(step),
            StepRound => {
                if self.fight().is_none_or(|b| b.outcome.is_some()) {
                    return Ok(());
                }
                if let Some(d) = &mut self.arena.drill {
                    d.step();
                } else {
                    self.arena.step_to = Some(self.arena.id);
                    self.book.paused = false;
                }
                self.arena.fast = false;
                self.arena.ledger = false;
            }
            Special => {
                if let Some(d) = &mut self.arena.drill {
                    d.battle.queue_signal()?;
                } else {
                    self.book.game.signal(self.arena.id)?;
                }
                self.arena.confirm_exit = false;
            }
            Passage(id, choice) => {
                self.book.game.divert(id, choice)?;
                self.note("海上指令已执行");
                self.cue(8);
            }
            Fit(k) => {
                self.book.game.shipyard(k)?;
                self.note("船舱升级完成");
                self.cue(2);
            }
            Port(i) => {
                if i == 0 {
                    self.open(Tab::Map);
                    self.select(HOME);
                    self.center_on(HOME);
                } else if i < PORTS_N {
                    self.select(sea_id(i));
                    self.open(Tab::Atlas);
                    self.chart.reveal(i, self.layout);
                }
            }
            ChartZoom(n) => self
                .chart
                .magnify(self.layout, 0.24 * n as f32, self.layout.map.mid()),
            ChartReset => self.chart.reset(),
            FindEnemy => {
                self.orders.clear();
                let g = self.game();
                let mut enemies = (1..COUNT)
                    .filter(|&i| {
                        g.places[i].side == Side::Red
                            && g.orders(i).contains(&Order::Raid)
                            && g.places[i].depleted_to <= g.time
                            && !g.marches.iter().any(|m| m.plan.dest == i)
                    })
                    .collect::<Vec<_>>();
                enemies.sort_by_key(|&i| g.defense(i) * 3 + (g.road(i).length() / 40.) as u32);
                if enemies.is_empty() {
                    return Err("没有可掠夺的据点，请等待敌军补给".into());
                }
                let select = if self.plan.order == Order::Raid {
                    enemies
                        .iter()
                        .position(|n| *n == self.plan.dest)
                        .map_or(0, |n| (n + 1) % enemies.len())
                } else {
                    0
                };
                let i = enemies[select];
                self.open(Tab::Map);
                self.select(i);
                self.center_on(i);
            }
            Watch(id) => self.watch(id),
            Tactic(choice) => {
                if let Some(d) = &mut self.arena.drill {
                    d.battle.choice = choice;
                } else {
                    self.book.game.change_order(self.arena.id, choice)?;
                }
                self.arena.confirm_exit = false;
            }
            Rally => {
                if let Some(d) = &mut self.arena.drill {
                    d.battle.queue_rally()?;
                } else {
                    self.book.game.rally(self.arena.id)?;
                }
                self.arena.confirm_exit = false;
                self.cue(7);
            }
            PullBack => {
                if self.arena.drill.is_some() {
                    self.leave_battle();
                    return Ok(());
                }
                if self.arena.confirm_exit {
                    self.book.game.withdraw(self.arena.id)?;
                    self.arena.confirm_exit = false;
                    self.arena.last_hit = None;
                    self.cue(4);
                } else {
                    self.arena.confirm_exit = true;
                }
            }
            FightSpeed => {
                self.arena.fast = !self.arena.fast;
                self.arena.step_to = None;
                if let Some(d) = &mut self.arena.drill {
                    d.paused = false;
                    d.stop_after_round = false;
                } else {
                    self.book.paused = false;
                }
            }
            ShowLedger => {
                self.arena.ledger = !self.arena.ledger;
                self.arena.replay = None;
            }
            Replay => {
                self.arena.replay = Some(Instant::now());
                self.arena.ledger = false;
                self.arena.step = None;
            }
            Verdict => {
                self.arena.replay = None;
                self.arena.step = None;
                self.arena.ledger = false;
                self.arena.last_hit = None;
            }
            FocusRound(i) => {
                self.arena.step = Some(i);
                self.arena.ledger = false;
                self.arena.replay = None;
            }
            HideBattle => self.leave_battle(),
            NextBattle => {
                if let Some(b) = self
                    .game()
                    .front
                    .live
                    .iter()
                    .find(|b| b.id != self.arena.id)
                {
                    self.watch(b.id);
                }
            }
            Open(t) => {
                if t == Tab::Orders
                    && self.tab != Tab::Frontline
                    && self.game().marches.is_empty()
                    && self.tab != Tab::Orders
                {
                    self.open(Tab::Frontline);
                    return Ok(());
                }
                if t == self.tab && t == Tab::Map {
                    self.reset_map();
                }
                self.open(if self.tab == t {
                    if t == Tab::Atlas {
                        Tab::Map
                    } else {
                        self.area_tab()
                    }
                } else {
                    t
                });
            }
            Close | Backdrop => {
                if self.tab == Tab::Victory {
                    self.book.paused = false;
                    self.persist();
                }
                self.open(if self.tab == Tab::Atlas {
                    Tab::Map
                } else {
                    self.area_tab()
                });
            }
            Surface | Radar => {}
            Overview => {
                self.orders.tracking = false;
                self.relocating = false;
                self.cam.overview = !self.cam.overview;
            }
            ToggleRadar => self.radar_visible = !self.radar_visible,
            EdgePan => {
                self.edges = !self.edges;
                self.edge = (0., 0.);
                self.note(if self.edges {
                    "已开启边缘滚屏"
                } else {
                    "已关闭边缘滚屏"
                });
            }
            Relocate => {
                self.relocating = !self.relocating;
                if self.relocating {
                    self.cam.focus(self.layout, DEFAULT_VIEW);
                    self.cam.zoom = self.cam.zoom.max(0.85);
                }
            }
            Place => {
                if self.relocating {
                    let at = cell(self.cam.world(self.layout, self.cursor));
                    self.book.game.relocate(self.building, at)?;
                    self.relocating = false;
                    self.note(format!("{}迁建完成", PROJECTS[self.building].name));
                }
            }
            Building(i) => {
                self.building = i;
                self.open(Tab::Build);
                self.cam.focus(self.layout, DEFAULT_VIEW);
            }
            Select(i) => {
                self.orders.clear();
                if self.cam.overview {
                    self.center_on(i);
                }
                self.select(i);
                self.open(Tab::Map);
            }
            Jump(i) => {
                self.orders.clear();
                if overseas(i) {
                    return self.apply_action(Port(i - COUNT), false);
                }
                if self.cam.overview {
                    self.center_on(i);
                }
                self.select(i);
                self.open(Tab::Map);
                self.center_on(i);
            }
            Mode(order) => {
                self.plan = self
                    .game()
                    .recommend(self.plan.dest, order, self.plan.span, None)
            }
            Span(span) => {
                self.plan = self.game().recommend(
                    self.plan.dest,
                    self.plan.order,
                    span,
                    Some(self.plan.officer),
                )
            }
            Auto => {
                self.plan =
                    self.game()
                        .recommend(self.plan.dest, self.plan.order, self.plan.span, None)
            }
            Officer(i) => {
                self.orders.clear();
                if !self.game().free(i) {
                    return Err("这名指挥官尚未回港".into());
                }
                self.plan =
                    self.game()
                        .recommend(self.plan.dest, self.plan.order, self.plan.span, Some(i));
                self.open(self.area_tab());
            }
            Adjust(i, n) => {
                self.plan.crew[i] = (self.plan.crew[i] as i32 + n * if shift { 5 } else { 1 })
                    .clamp(0, self.game().stationed[i] as i32)
                    as u32;
            }
            MaxUnit(i) => {
                let max = self.game().stationed[i];
                self.plan.crew[i] = if self.plan.crew[i] == max { 0 } else { max };
            }
            Send => {
                self.game().check(self.plan)?;
                let q = self.game().quote(self.plan);
                let overflow = q
                    .haul
                    .iter()
                    .zip(self.game().stores)
                    .any(|(&a, b)| a + b > self.game().limit());
                if self.game().land_plan(self.plan) {
                    if q.power < q.defense {
                        self.open(Tab::Confirm);
                    } else {
                        self.send()?;
                    }
                } else if self.plan.order.battle()
                    && self.game().forecast(self.plan).outcome
                        != Some(iron_harbor::combat::ResultKind::Win)
                    || overflow
                {
                    self.open(Tab::Confirm);
                } else {
                    self.send()?;
                }
            }
            Accept => self.send()?,
            Recall(id) => {
                self.book.game.recall(id)?;
                self.note("已发出召回指令");
            }
            Start(i) => {
                self.book.game.upgrade(i)?;
                self.note(format!("{}已排入队列", PROJECTS[i].name));
            }
            Amount(n) => {
                self.amount =
                    (self.amount as i32 + n * if shift { 5 } else { 1 }).clamp(1, 50) as u32
            }
            Train(i) => {
                self.book.game.train(i, self.amount)?;
                self.note(format!("{} × {} 开始整备", UNITS[i], self.amount));
            }
            Turn(n) => {
                self.page = (self.page as i32 + n).clamp(0, self.page_count() as i32 - 1) as usize;
            }
            Speed => {
                self.book.speed = (self.book.speed + 1) % SPEEDS.len();
                self.book.paused = false;
            }
            Pause => {
                if let Some(d) = &mut self.arena.drill {
                    d.toggle();
                    return Ok(());
                }
                self.arena.step_to = None;
                self.book.paused = !self.book.paused;
                if self.tab != Tab::Combat {
                    self.note(if self.book.paused {
                        "已暂停 · 空格继续"
                    } else {
                        "继续战役"
                    });
                }
            }
            Target => {
                let i = if self.tab == Tab::Build {
                    HOME
                } else {
                    self.plan.dest
                };
                self.center_on(i);
            }
            Zoom(n) => self
                .cam
                .magnify(self.layout, n as f32 * 0.19, self.layout.map.mid()),
            ResetMap => self.reset_map(),
            Labels => self.labels = !self.labels,
            Reduced => self.book.reduced = !self.book.reduced,
            Audio => {
                self.book.sound = !self.book.sound;
                self.cue(2);
            }
            Save => {
                if self.writer.is_none() {
                    return Err("当前无法写入存档".into());
                }
                self.note("正在保存战役…");
            }
            Difficulty => self.new_hard = !self.new_hard,
            Scenario => self.new_winter = !self.new_winter,
            Slot(i) => {
                if i != self.book.current {
                    self.book.switch(i, self.new_hard, self.new_winter);
                    self.book.game.enter_field();
                    self.orders = Default::default();
                    self.chart = Chart::default();
                    self.select(HOME);
                    self.open(Tab::Map);
                    self.new_winter = !self.game().winter;
                    self.building = 0;
                    self.amount = 5;
                    self.fraction = 0.;
                    self.reset_map();
                    self.note(format!("战役 {} 已就绪", i + 1));
                }
            }
            Objective => {
                self.orders.clear();
                let stage = self.game().objective();
                if self.game().winter {
                    let (i, mut mode) = match stage {
                        Some(0) => (MILL, Order::Gather),
                        Some(1) => (11, Order::Claim),
                        Some(2) => (11, Order::Relief),
                        Some(3) => (
                            (1..COUNT)
                                .find(|&i| self.game().orders(i).contains(&Order::Raid))
                                .unwrap_or(FORT),
                            Order::Raid,
                        ),
                        Some(4) => (4, Order::Claim),
                        Some(5) => (5, Order::Claim),
                        _ => (FORT, Order::Claim),
                    };
                    if !self.game().orders(i).contains(&mode) {
                        mode = self.game().orders(i)[0];
                    }
                    self.open(Tab::Map);
                    self.center_on(i);
                    self.plan = self.game().recommend(i, mode, 0, None);
                    return Ok(());
                }
                self.open(match stage {
                    Some(2) => Tab::Army,
                    Some(3) => Tab::Build,
                    _ => Tab::Map,
                });
                let dest = match stage {
                    Some(0 | 1) => MILL,
                    Some(4) => TOWN,
                    Some(5) => STATION,
                    Some(6) => FORT,
                    _ => HOME,
                };
                if dest > 0 {
                    self.select(dest);
                    self.center_on(dest);
                    if stage != Some(0) {
                        self.plan = self.game().recommend(dest, Order::Claim, 0, None);
                    }
                }
            }
        }
        Ok(())
    }
    fn point(&self, p: gpui::Point<gpui::Pixels>) -> Point {
        (
            f32::from(p.x) / self.layout.scale,
            f32::from(p.y) / self.layout.scale,
        )
    }
    pub(crate) fn hit(&self, pt: Point) -> Option<Action> {
        self.hits
            .borrow()
            .iter()
            .rev()
            .find(|h| h.area.has(pt))
            .map(|h| h.action)
    }
    fn mouse_down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(w);
        self.keyboard = None;
        self.dragged = false;
        self.drag = None;
        let pt = self.point(e.position);
        self.cursor = pt;
        self.edge = (0., 0.);
        self.down = self.hit(pt);
        if self.tab == Tab::Map
            && self.begin_pointer(pt, e.modifiers.shift, e.modifiers.alt, e.click_count)
        {
            self.down = None;
            cx.notify();
            return;
        }
        if self.tab == Tab::Atlas
            && self.layout.map.has(pt)
            && matches!(self.down, None | Some(Action::Port(_)))
        {
            self.drag = Some((pt, self.chart.center));
            cx.notify();
            return;
        }
        if self.down == Some(Action::Radar) {
            self.orders.tracking = false;
            self.cam.on_radar(self.layout, pt);
            cx.notify();
            return;
        }
        if self.probe.is_some() {
            eprintln!(
                "pointer down {:.0},{:.0} {:?} active={}",
                pt.0,
                pt.1,
                self.down,
                w.is_window_active()
            );
        }
        if self.down.is_none()
            && pt.1 < self.layout.top
            && matches!(self.tab, Tab::Map | Tab::Build | Tab::Atlas)
        {
            if e.click_count == 2 {
                w.zoom_window();
            } else {
                w.start_window_move();
            }
        } else if self.map_mode()
            && self.layout.map.has(pt)
            && matches!(
                self.down,
                None | Some(Action::Select(_) | Action::Building(_) | Action::Place)
            )
        {
            self.drag = Some((pt, self.cam.center));
        }
        cx.notify();
    }
    fn mouse_move(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let pt = self.point(e.position);
        self.cursor = pt;
        if self.orders.dragging() {
            self.move_pointer(pt);
            cx.notify();
            return;
        }
        if self.down == Some(Action::Radar) && e.pressed_button == Some(MouseButton::Left) {
            self.cam.on_radar(self.layout, pt);
            cx.notify();
            return;
        }
        if self.relocating {
            cx.notify();
        }
        let m = self.layout.map;
        let prev = self.edge;
        self.edge = (0., 0.);
        if self.edges
            && self.map_mode()
            && !self.cam.overview
            && m.has(pt)
            && self.down.is_none()
            && !Camera::radar(self.layout).inset(-12.).has(pt)
        {
            let edge = |p: f32, max: f32| {
                ((p - max + 13.) / 13.).clamp(0., 1.) - ((13. - p) / 13.).clamp(0., 1.)
            };
            self.edge = (edge(pt.0, m.w), edge(pt.1 - m.y, m.h));
        }
        if self.edge != prev {
            cx.notify();
        }
        if let Some((start, base)) = self.drag
            && e.pressed_button == Some(MouseButton::Left)
            && distance(start, pt) > 4.
        {
            let unit = self.cam.unit(self.layout);
            if self.tab == Tab::Atlas {
                self.chart.pan(self.layout, start, base, pt);
            } else if !self.cam.overview {
                self.cam.focus(
                    self.layout,
                    (
                        base.0 + (start.0 - pt.0) / unit,
                        base.1 + (start.1 - pt.1) / unit,
                    ),
                );
            }
            self.dragged = true;
            self.down = None;
            cx.notify();
        }
        let target = self.hit(pt);
        if target != self.hover
            || self.keyboard.is_some()
            || self.tab == Tab::Map && !self.orders.pick.is_empty()
        {
            self.hover = target;
            self.keyboard = None;
            cx.notify();
        }
    }
    fn mouse_up(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.cursor = self.point(e.position);
        if self.orders.dragging() {
            self.tick();
            self.finish_pointer(self.cursor);
            self.down = None;
            cx.notify();
            return;
        }
        let a = self.hit(self.cursor);
        self.drag = None;
        self.hover = a;
        if self.probe.is_some() {
            eprintln!(
                "pointer up {a:?} pressed={:?} dragged={}",
                self.down, self.dragged
            );
        }
        if let Some(act) = self.down.take()
            && !self.dragged
            && Some(act) == a
        {
            self.perform(act, e.modifiers.shift);
        }
        self.dragged = false;
        cx.notify();
    }
    fn scroll(&mut self, e: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        let pt = self.point(e.position);
        let dy = f32::from(e.delta.pixel_delta(px(34.)).y);
        if self.orders.dragging() {
            return;
        }
        self.orders.tracking = false;
        if self.tab == Tab::Atlas && self.layout.map.has(pt) {
            self.chart
                .magnify(self.layout, (dy * 0.004).clamp(-0.28, 0.28), pt);
            self.hover = None;
            cx.notify();
        } else if self.map_mode() && self.layout.map.has(pt) {
            self.cam
                .magnify(self.layout, (dy * 0.004).clamp(-0.25, 0.25), pt);
            self.hover = self.hit(pt);
            cx.notify();
        } else if self.page_count() > 1 {
            self.scroll_sum += dy;
            if self.scroll_sum.abs() > 54. {
                self.perform(
                    Action::Turn(if self.scroll_sum > 0. { -1 } else { 1 }),
                    false,
                );
                self.scroll_sum = 0.;
                cx.notify();
            }
        }
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        use Action::*;
        if e.is_held {
            return;
        }
        let k = e.keystroke.key.as_str();
        let md = e.keystroke.modifiers;
        // Keep Ctrl+1..4 available for control groups on Windows.
        let shortcut = if cfg!(target_os = "windows") {
            md.control && matches!(k, "s" | "f")
        } else {
            md.platform
        };
        if shortcut {
            if k == "s" {
                self.perform(Save, false);
                cx.notify();
            } else if k == "f" {
                w.toggle_fullscreen();
            }
            return;
        }
        if cfg!(target_os = "windows") && k == "f11" {
            w.toggle_fullscreen();
            return;
        }
        if self.tab == Tab::Map && self.field_key(k, md.shift, md.control) {
            self.keyboard = None;
            cx.notify();
            return;
        }
        if self.tab == Tab::Combat && k != "tab" {
            use iron_harbor::combat::Move;
            let over = self.fight().is_none_or(|b| b.outcome.is_some());
            let a = match k {
                "escape" => HideBattle,
                "enter" | "return" => self.keyboard.unwrap_or(HideBattle),
                "space" if !over => Pause,
                "t" if !over => FightSpeed,
                "n" if !over => StepRound,
                "left" | "right" if over => {
                    let count = self.fight().map_or(0, |b| b.rounds.len());
                    let n = self.arena.shown_round(count);
                    FocusRound(if k == "left" {
                        n.saturating_sub(1)
                    } else {
                        (n + 1).min(count)
                    })
                }
                "1" | "2" | "3" if !over => {
                    Tactic(Some(Move::ALL[(k.as_bytes()[0] - b'1') as usize]))
                }
                "4" if !over => Rally,
                "5" if !over => Special,
                "0" if !over => Tactic(None),
                "r" if over => Replay,
                "end" if over => Verdict,
                "l" => ShowLedger,
                _ => return,
            };
            self.keyboard = None;
            self.perform(a, false);
            cx.notify();
            return;
        }
        if self.tab == Tab::Drills {
            let count = iron_harbor::drill::COURSES.len();
            let a = match k {
                "left" => Some(Lesson((self.course + count - 1) % count)),
                "right" => Some(Lesson((self.course + 1) % count)),
                "1" | "2" | "3" | "4" => Some(Instructor((k.as_bytes()[0] - b'1') as usize)),
                "n" => Some(BeginDrill(true)),
                "enter" | "return" if self.keyboard.is_none() => Some(BeginDrill(false)),
                "space" | "t" => return,
                _ => None,
            };
            if let Some(a) = a {
                self.keyboard = None;
                self.perform(a, false);
                cx.notify();
                return;
            }
        }
        if self.tab == Tab::Atlas {
            let i = self.plan.dest - COUNT;
            let special = match k {
                "left" => Some(Port(if i == 1 { PORTS_N - 1 } else { i - 1 })),
                "right" => Some(Port(i % (PORTS_N - 1) + 1)),
                "0" | "g" => Some(ChartReset),
                "-" => Some(ChartZoom(-1)),
                "=" | "+" => Some(ChartZoom(1)),
                "i" => Some(Open(Tab::Shipyard)),
                _ => None,
            };
            if let Some(a) = special {
                self.perform(a, false);
                cx.notify();
                return;
            }
        }
        if self.map_mode()
            && let Some(i) = ["w", "a", "s", "d"].iter().position(|v| *v == k)
        {
            self.orders.tracking = false;
            self.keys[i] = true;
            self.cam.overview = false;
            self.pan_at = Instant::now();
            cx.notify();
            return;
        }
        if k == "escape" && self.relocating {
            self.relocating = false;
            cx.notify();
            return;
        }
        if k == "escape" && self.cam.overview && self.map_mode() {
            self.cam.overview = false;
            cx.notify();
            return;
        }
        if k == "tab" {
            let mut items = Vec::new();
            for h in self.hits.borrow().iter() {
                if !matches!(h.action, Backdrop | Surface) && !items.contains(&h.action) {
                    items.push(h.action);
                }
            }
            if !items.is_empty() {
                let at = self
                    .keyboard
                    .and_then(|v| items.iter().position(|a| a == &v));
                let index = if md.shift {
                    at.unwrap_or(0).checked_sub(1).unwrap_or(items.len() - 1)
                } else {
                    at.map_or(0, |i| (i + 1) % items.len())
                };
                self.keyboard = Some(items[index]);
                cx.notify();
            }
            return;
        }
        let key = match k {
            "escape" => {
                if self.tab == Tab::Map {
                    ResetMap
                } else {
                    Close
                }
            }
            "enter" | "return" => {
                if let Some(a) = self.keyboard {
                    a
                } else {
                    match self.tab {
                        Tab::Map | Tab::Atlas
                            if self.plan.dest != HOME
                                && !self
                                    .game()
                                    .marches
                                    .iter()
                                    .any(|m| m.plan.dest == self.plan.dest) =>
                        {
                            Send
                        }
                        Tab::Confirm => Accept,
                        Tab::Victory => Close,
                        _ => return,
                    }
                }
            }
            "space" => Pause,
            "t" => Speed,
            "h" | "?" => Open(Tab::Help),
            "o" => Open(Tab::Settings),
            "1" | "2" | "3" | "4" | "5" | "6" => Open(NAV[(k.as_bytes()[0] - b'1') as usize]),
            "m" => Open(Tab::Campaign),
            "n" => Open(Tab::Frontline),
            "y" => Direct(crate::command::Control::Threat),
            "x" => Open(Tab::Drills),
            "7" | "z" => Open(Tab::Atlas),
            "r" => Open(Tab::Resources),
            "i" if !overseas(self.plan.dest) && self.plan.dest != HOME => Open(Tab::Intel),
            "left" | "right" if self.page_count() > 1 => Turn(if k == "left" { -1 } else { 1 }),
            "left" | "right" if self.tab == Tab::Map => {
                Jump((self.plan.dest + if k == "left" { COUNT - 1 } else { 1 }) % COUNT)
            }
            "0" => ResetMap,
            "v" if self.map_mode() => ToggleRadar,
            "g" if self.map_mode() => Overview,
            "f" if self.map_mode() || self.tab == Tab::Atlas => FindEnemy,
            "e" if self.map_mode() => EdgePan,
            "=" | "+" => Zoom(1),
            "-" => Zoom(-1),
            "l" => Labels,
            "b" => Jump(0),
            _ => return,
        };
        self.keyboard = None;
        self.perform(key, md.shift);
        cx.notify();
    }
}

impl Render for Harbor {
    fn render(&mut self, win: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.layout = layout(win);
        if self.ground.key != (self.game().seed, self.game().winter) {
            self.ground.release(win);
            self.ground = Landscape::bake(self.game().terrain(), self.game().winter);
        }
        self.update_camera(win);
        self.chart.clamp(self.layout);
        self.tick();
        self.front = win.is_window_active();
        if let Some(t) = self.game().threat {
            if !self
                .incoming
                .as_ref()
                .is_some_and(|v| (v.0, v.1, v.2) == (self.game().seed, t.source, t.site))
            {
                self.incoming = Some((
                    self.game().seed,
                    t.source,
                    t.site,
                    self.game().terrain().between(t.source, t.site),
                ));
            }
        } else {
            self.incoming = None;
        }
        let active = self.animating(win.is_window_active());
        if active {
            win.request_animation_frame();
        }
        let view = cx.entity();
        let cursor = if self.dragged {
            CursorStyle::ClosedHand
        } else if self.hover.is_some()
            && !matches!(self.hover, Some(Action::Backdrop | Action::Surface))
        {
            CursorStyle::PointingHand
        } else {
            CursorStyle::Arrow
        };
        div()
            .id("strategy")
            .size_full()
            .track_focus(&self.focus)
            .cursor(cursor)
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(|s, e: &KeyUpEvent, _, cx| {
                if let Some(i) = ["w", "a", "s", "d"]
                    .iter()
                    .position(|v| *v == e.keystroke.key)
                {
                    s.keys[i] = false;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                    let pt = s.point(e.position);
                    if s.tab == Tab::Map && s.layout.map.has(pt) {
                        s.orders.pan(pt, s.cam.center);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|s, _, _, cx| {
                    s.orders.cancel_pointer();
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Middle,
                cx.listener(|s, _, _, cx| {
                    s.orders.cancel_pointer();
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                    let pt = s.point(e.position);
                    if s.tab == Tab::Map && s.layout.map.has(pt) {
                        s.tick();
                        s.orders.cancel_pointer();
                        s.down = None;
                        s.right_order(pt, e.modifiers.shift);
                        cx.notify();
                        return;
                    }
                    if s.relocating {
                        s.relocating = false;
                    } else if s.tab == Tab::Combat {
                        s.leave_battle();
                    } else if !s.map_mode() {
                        s.open(if s.tab == Tab::Atlas {
                            Tab::Map
                        } else {
                            s.area_tab()
                        });
                    } else {
                        s.cam.overview = false;
                        s.open(Tab::Map);
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.drag = None;
                    s.orders.cancel_pointer();
                    s.down = None;
                    s.dragged = false;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_scroll_wheel(cx.listener(Self::scroll))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, win, cx| {
                        let start = Instant::now();
                        view.update(cx, |s, cx| {
                            let mut hits = s.hits.borrow_mut();
                            hits.clear();
                            let mut p = Pen {
                                win,
                                cx,
                                art: &s.art,
                                scene: s.art.scene(s.game().winter),
                                layout: s.layout,
                                hover: s.keyboard.or(s.hover),
                                down: s.down,
                                hits: &mut hits,
                            };
                            s.paint(&mut p);
                            #[cfg(target_os = "windows")]
                            if s.verify_frame {
                                s.verify_frame = false;
                                assert!(s.writer.is_some() && s.save_error.is_none());
                                assert!(!hits.is_empty() && s.game().validate());
                                // Only reached after GPUI has built the actual first
                                // scene, loaded embedded textures and shaped Chinese text.
                                cx.defer_in(win, |s, _, cx| {
                                    s.finish();
                                    std::fs::write(directory().join("frame-ok"), "1")
                                        .expect("write smoke result");
                                    cx.quit();
                                });
                            }
                            if let Some(probe) = &s.probe {
                                probe.borrow_mut().sample(start, active, s.tab);
                            }
                        });
                    },
                )
                .size_full(),
            )
    }
}
