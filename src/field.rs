//! The persistent land battle. Field clock runs in tenths of a second; positions
//! are integer world pixels. A reserve sprite mirrors one stationed unit. Sending
//! it changes its duty and debits the roster in the same transaction.
pub use crate::movement::{Coord, at, d2, grid, point};
use crate::{
    combat::{HP, headcount},
    game::*,
    movement::Paths,
    terrain::*,
    world::*,
};
use serde::{Deserialize, Serialize};
pub const HZ: u64 = 10;
pub const REPAIR: Cargo = [0, 45, 35, 0];
pub const MAX_RED: usize = 76;

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Duty {
    Reserve,
    Hold,
    Move(Cell),
    Charge(Cell),
    Hunt(u32),
    Take(usize),
    Raid(usize),
    Collect(usize),
    Home,
    Assault,
    Retreat(usize),
}
impl Duty {
    pub fn site(self) -> Option<usize> {
        match self {
            Self::Take(i) | Self::Raid(i) | Self::Collect(i) | Self::Retreat(i) => Some(i),
            Self::Home | Self::Assault => Some(HOME),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Reserve => "驻防",
            Self::Hold => "待命",
            Self::Move(_) => "移动",
            Self::Charge(_) => "推进",
            Self::Hunt(_) => "追击",
            Self::Take(_) => "占领",
            Self::Raid(_) => "掠夺",
            Self::Collect(_) => "采集",
            Self::Home => "回营",
            Self::Assault => "进攻母港",
            Self::Retreat(_) => "押运返营",
        }
    }
}
#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Waypoint {
    pub goal: Cell,
    pub slot: Cell,
    pub advance: bool,
}
impl Waypoint {
    pub fn duty(self) -> Duty {
        if self.advance {
            Duty::Charge(self.goal)
        } else {
            Duty::Move(self.goal)
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub red: bool,
    pub kind: usize,
    pub pos: Coord,
    pub prev: Coord,
    pub hp: u32,
    pub duty: Duty,
    pub slot: Cell,
    pub origin: usize,
    pub captain: Option<usize>,
    pub next: u64,
    pub hit: u64,
    pub fired: u64,
    pub face: Coord,
    pub load: Cargo,
    pub work: u32,
    pub group: u8,
    pub batch: u32,
    #[serde(default)]
    pub gathered: bool,
    #[serde(default)]
    pub accomplished: bool,
    #[serde(default)]
    pub route: Vec<Waypoint>,
}
impl Unit {
    pub fn at_base(&self) -> bool {
        self.duty == Duty::Reserve
    }
    pub fn loc(&self, blend: f32) -> Point {
        let (x, y) = self.prev;
        (
            x as f32 + (self.pos.0 - x) as f32 * blend,
            y as f32 + (self.pos.1 - y) as f32 * blend,
        )
    }
    pub fn capacity(&self) -> u32 {
        [10, 35, 100][self.kind]
    }
    pub fn cargo(&self) -> u32 {
        self.load.iter().sum()
    }
    pub fn recent(&self, t: u64) -> bool {
        (self.fired > 0 && t < self.fired + 16) || (self.hit > 0 && t < self.hit + 16)
    }
    pub(crate) fn reset(&mut self, order: Duty, slot: Cell) {
        self.duty = order;
        self.slot = slot;
        self.work = 0;
        self.route.clear();
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Post {
    pub damage: u32,
    pub last_hit: u64,
    pub ready: u64,
    pub capture: i32,
    pub raiding: u32,
    pub exhausted: u64,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Target {
    Actor(u32),
    Flag(usize),
    Gate,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Shot {
    pub from: Coord,
    pub to: Coord,
    pub red: bool,
    pub target: Target,
    pub power: u32,
    pub at: u64,
    pub heal: bool,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Crate {
    pub pos: Coord,
    pub cargo: Cargo,
    pub until: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spark {
    Hit,
    Heal,
    Down,
    Wreck,
    Secure,
    Load,
    Repair,
    Breach,
}
#[derive(Debug, Clone, Copy)]
pub struct Effect {
    pub pos: Coord,
    pub at: u64,
    pub style: Spark,
    pub value: u32,
    pub red: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Score {
    pub lost: Crew,
    pub killed: Crew,
    pub flags: u32,
    pub raids: u32,
    pub repelled: u32,
    pub taken: u32,
    pub recovered: u32,
    pub breaches: u32,
    pub income: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct War {
    pub step: u64,
    pub units: Vec<Unit>,
    pub shots: Vec<Shot>,
    pub drops: Vec<Crate>,
    pub posts: [Post; COUNT],
    pub hq_damage: u32,
    pub hq_hit: u64,
    pub hq_next: u64,
    pub enemy_stock: u32,
    pub next_wave: u64,
    pub wave: u32,
    pub objective: usize,
    pub launch: usize,
    pub stats: Score,
    pub defeated: bool,
    pub next_repair: u64,
    pub next_id: u32,
    pub last_alarm: u64,
    pub attack_since: u64,
    pub focus: u32,
    pub buff_until: u64,
    pub skill: usize,
    #[serde(skip)]
    pub effects: Vec<Effect>,
    #[serde(skip)]
    pub(crate) paths: Paths,
}

impl War {
    fn start(g: &Game) -> Self {
        Self {
            step: 0,
            units: Vec::new(),
            shots: Vec::new(),
            drops: Vec::new(),
            posts: [Post::default(); COUNT],
            hq_damage: 0,
            hq_hit: 0,
            hq_next: 0,
            enemy_stock: 145,
            next_wave: 75,
            wave: 0,
            objective: MILL,
            launch: 12,
            stats: Score::default(),
            defeated: false,
            next_repair: 0,
            next_id: 1,
            last_alarm: 0,
            attack_since: 0,
            focus: g.ocean.fittings[2] * 30,
            buff_until: 0,
            skill: 0,
            effects: Vec::new(),
            paths: Paths::default(),
        }
    }
    pub fn get(&self, id: u32) -> Option<&Unit> {
        self.units
            .binary_search_by_key(&id, |u| u.id)
            .ok()
            .map(|idx| &self.units[idx])
    }
    pub fn deployed(&self) -> u32 {
        self.units.iter().filter(|u| !u.red && !u.at_base()).count() as u32
    }
    pub fn red_count(&self) -> usize {
        self.units.iter().filter(|u| u.red).count()
    }
    pub fn commander_busy(&self, i: usize) -> bool {
        self.units.iter().any(|u| u.captain == Some(i))
    }
    pub fn hq_cap(g: &Game) -> u32 {
        145_000 + g.levels[0] * 32_000 + g.levels[11] * 16_000
    }
    pub fn gate(&self, g: &Game) -> u32 {
        Self::hq_cap(g).saturating_sub(self.hq_damage)
    }
    pub fn max_wall(g: &Game, i: usize) -> u32 {
        let power = if g.owns(i) {
            g.base_rating(i)
        } else {
            g.defense(i)
        };
        power.max(18) * 630
    }
    pub fn wall(&self, g: &Game, i: usize) -> u32 {
        Self::max_wall(g, i).saturating_sub(self.posts[i].damage)
    }
    pub fn attacking(&self) -> bool {
        self.units.iter().any(|u| u.red && u.duty == Duty::Assault)
    }
    pub fn hot(&self) -> bool {
        !self.shots.is_empty()
            || self.step < self.hq_hit + 20 && self.hq_hit != 0
            || self.units.iter().any(|u| u.recent(self.step))
    }
    pub fn threat(&self) -> Option<&Unit> {
        self.units.iter().filter(|u| u.red).min_by_key(|u| {
            (
                u.duty != Duty::Assault,
                matches!(u.duty, Duty::Retreat(_)),
                d2(u.pos, at(CAMP[0])),
            )
        })
    }
    pub fn moving(&self) -> bool {
        !self.defeated
            && (!self.effects.is_empty()
                || !self.shots.is_empty()
                || self.units.iter().any(|u| {
                    u.recent(self.step)
                        || u.prev != u.pos
                        || !matches!(u.duty, Duty::Reserve | Duty::Hold)
                }))
    }
    pub fn seconds(&self, deadline: u64) -> u64 {
        deadline.saturating_sub(self.step).div_ceil(HZ)
    }
    pub fn waypoint(&self, g: &Game, u: &Unit) -> Option<Coord> {
        match u.duty {
            Duty::Move(_) | Duty::Charge(_) => Some(at(u.slot)),
            Duty::Hunt(id) => self.get(id).map(|u| u.pos),
            duty => duty.site().map(|i| at(g.terrain().spots[i])),
        }
    }
    pub(crate) fn effect(&mut self, pos: Coord, style: Spark, value: u32, red: bool) {
        if self.effects.len() < 400 {
            self.effects.push(Effect {
                pos,
                at: self.step,
                style,
                value,
                red,
            });
        }
    }
    pub(crate) fn spawn(
        &mut self,
        kind: usize,
        c: Cell,
        red: bool,
        origin: usize,
        duty: Duty,
        slot: Cell,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        self.units.push(Unit {
            id,
            kind,
            red,
            origin,
            pos: at(c),
            prev: at(c),
            hp: HP[kind],
            duty,
            slot,
            captain: None,
            next: self.step + u64::from(id % 6),
            hit: 0,
            fired: 0,
            face: if red { (-1, 1) } else { (1, 1) },
            load: [0; 4],
            work: 0,
            group: 0,
            route: vec![],
            gathered: false,
            accomplished: false,
            batch: if red { self.wave } else { 0 },
        });
    }
    // Keep trained, dispatched and returned units in a one-to-one relationship
    // with the existing campaign roster. Do not mint units when changing selection.
    pub(crate) fn sync(&mut self, g: &Game) {
        let mut existing = [0; 3];
        for u in &self.units {
            if u.at_base() {
                existing[u.kind] += 1;
            }
        }
        if existing == g.stationed {
            return;
        }
        let mut keep = g.stationed;
        self.units.retain(|u| {
            !u.at_base()
                || if keep[u.kind] > 0 {
                    keep[u.kind] -= 1;
                    true
                } else {
                    false
                }
        });
        let mut occupied: Vec<_> = self
            .units
            .iter()
            .filter(|u| u.at_base())
            .map(|u| u.slot)
            .collect();
        for (k, n) in keep.into_iter().enumerate() {
            for _ in 0..n {
                let c = parade(g, k, &occupied);
                self.spawn(k, c, false, HOME, Duty::Reserve, c);
                occupied.push(c);
            }
        }
    }
}
pub(crate) fn parade(g: &Game, kind: usize, used: &[Cell]) -> Cell {
    let first = [(48, 92), (48, 81), (60, 87)][kind];
    let width = [8, 8, 2][kind];
    let legal = |c: Cell| {
        g.terrain().reachable(c)
            && !used.contains(&c)
            && g.camp.iter().all(|&b| d2(at(c), at(b)) >= 39 * 39)
    };
    for i in 0..42 {
        let c = match kind {
            0 if i < 16 => (first.0 + i % width, first.1 + (i / width) * 2),
            0 => (first.0 + (i - 16) % width, first.1 + 4 + (i - 16) / width),
            1 => (first.0 + i % width, first.1 - (i / width) * 2),
            _ => (first.0 + i % width * 2, first.1 + (i / width) * 2),
        };
        if legal(c) {
            return c;
        }
    }
    for r in 3i32..30 {
        for y in -r..=r {
            for x in -r..=r {
                if x.abs().max(y.abs()) == r {
                    let c = (CAMP[0].0 + x, CAMP[0].1 + y);
                    if legal(c) {
                        return c;
                    }
                }
            }
        }
    }
    CAMP[0]
}

impl Game {
    pub fn enter_field(&mut self) {
        if self.field.is_some() {
            return;
        }
        let mut war = War::start(self);
        // A previously announced counterattack becomes the next physical party.
        if let Some(t) = self.threat.take() {
            war.objective = t.site;
            war.launch = t.source;
            war.next_wave = 30;
        }
        self.next_attack = 0;
        war.sync(self);
        self.field = Some(war);
    }
    pub(crate) fn sync_field(&mut self) {
        if let Some(mut w) = self.field.take() {
            w.sync(self);
            self.field = Some(w);
        }
    }
    pub fn land_plan(&self, p: Plan) -> bool {
        self.field.is_some() && p.dest < COUNT && p.order.battle()
    }
    pub(crate) fn launch_field(&mut self, p: Plan) -> Result<(), String> {
        let q = self.quote(p);
        let mut wanted = p.crew;
        let w = self.field.as_ref().ok_or("尚未进入战区")?;
        let selection = w
            .units
            .iter()
            .filter(|u| {
                u.at_base() && wanted[u.kind] > 0 && {
                    wanted[u.kind] -= 1;
                    true
                }
            })
            .map(|u| u.id)
            .collect::<Vec<_>>();
        if wanted != [0; 3] {
            return Err("营区兵力已变化".into());
        }
        let duty = if p.order == Order::Claim {
            Duty::Take(p.dest)
        } else {
            Duty::Raid(p.dest)
        };
        if !self.can_pay(q.cost) {
            return Err("物资不足".into());
        }
        self.direct(&selection, duty, Some(p.officer), false)?;
        self.pay(q.cost)?;
        self.report(
            Channel::Dispatch,
            p.dest,
            format!(
                "{} · {}{}",
                OFFICERS[p.officer],
                p.order.name(),
                SITES[p.dest].name
            ),
            format!("{} 个单位已出营，可在地图上直接指挥。", headcount(p.crew)),
        );
        Ok(())
    }
    pub fn command(&mut self, selection: &[u32], duty: Duty) -> Result<usize, String> {
        self.direct(selection, duty, None, false)
    }
    pub fn append_move(&mut self, selection: &[u32], duty: Duty) -> Result<usize, String> {
        if !matches!(duty, Duty::Move(_) | Duty::Charge(_)) {
            return Err("只能追加移动或推进路点".into());
        }
        self.direct(selection, duty, None, true)
    }
    fn direct(
        &mut self,
        selection: &[u32],
        duty: Duty,
        captain: Option<usize>,
        append: bool,
    ) -> Result<usize, String> {
        let w = self.field.as_ref().ok_or("未进入战区")?;
        if w.defeated {
            return Err("先重整港区守备".into());
        }
        let mut ids: Vec<_> = selection
            .iter()
            .copied()
            .filter(|&id| w.get(id).is_some_and(|u| !u.red))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return Err("请先选择己方单位".into());
        }
        if append && ids.iter().any(|&id| w.get(id).unwrap().route.len() >= 6) {
            return Err("每个单位最多追加六个路点".into());
        }
        let armed = ids.iter().any(|&id| w.get(id).unwrap().kind != 2);
        let map = self.terrain();
        let mut task = duty;
        let (key, ring) = match duty {
            Duty::Take(i) | Duty::Raid(i) | Duty::Collect(i) => {
                if !(1..COUNT).contains(&i) {
                    return Err("请选陆地据点".into());
                }
                if self.live_at(i).is_some()
                    || self
                        .marches
                        .iter()
                        .any(|m| m.plan.dest == i && m.plan.order.battle() && m.leg != Leg::Back)
                {
                    return Err("有旧版交锋尚未结束".into());
                }
                if matches!(duty, Duty::Take(_)) && self.owns(i) {
                    return Err("已控制此地，可就近驻守".into());
                }
                if i == FORT && (!self.fort_open() || !matches!(duty, Duty::Take(_))) {
                    return Err(if self.winter {
                        "需完成救援并控制油田和船坞"
                    } else {
                        "需先控制石桥镇和枫林站"
                    }
                    .into());
                }
                if matches!(duty, Duty::Raid(_))
                    && (self.places[i].side != Side::Red || self.places[i].depleted_to > self.time)
                {
                    return Err("仅可掠夺补货完毕的敌方据点".into());
                }
                if matches!(duty, Duty::Collect(_)) {
                    if self.places[i].side == Side::Red {
                        return Err("敌方据点需要先夺取".into());
                    }
                    if w.posts[i].exhausted > w.step {
                        return Err("资源尚未恢复".into());
                    }
                } else if !armed {
                    return Err("请增派卫队或工兵".into());
                }
                (map.spots[i], true)
            }
            Duty::Move(c) | Duty::Charge(c) => {
                let c = map.landing(c).ok_or("深水区无法通行，请选择陆地或桥梁")?;
                task = if matches!(duty, Duty::Move(_)) {
                    Duty::Move(c)
                } else {
                    Duty::Charge(c)
                };
                (c, false)
            }
            Duty::Home => (CAMP[0], true),
            Duty::Hunt(id) => {
                let target = w.get(id).filter(|u| u.red).ok_or("目标已离开战场")?;
                if !armed {
                    return Err("运输车无法单独追击".into());
                }
                (grid(target.pos), true)
            }
            Duty::Hold => (CAMP[0], false),
            _ => return Err("无效指令".into()),
        };
        let mut slots = if task == Duty::Hold {
            vec![]
        } else {
            crate::movement::formation(map, key, ids.len(), ring)
        };
        // Match the left-to-right order of the formation to reduce crossings.
        ids.sort_unstable_by_key(|&id| {
            let u = w.get(id).unwrap();
            (u.pos.1 / 18, u.pos.0, id)
        });
        slots.sort_unstable_by_key(|&(x, y)| (y, x));
        let mut w = self.field.take().unwrap();
        for (j, id) in ids.iter().enumerate() {
            let k = w.units.binary_search_by_key(id, |u| u.id).unwrap();
            let u = &mut w.units[k];
            if append && matches!(u.duty, Duty::Move(_) | Duty::Charge(_)) {
                u.route.push(Waypoint {
                    goal: key,
                    slot: slots[j],
                    advance: matches!(task, Duty::Charge(_)),
                });
                continue;
            }
            if u.at_base() {
                if matches!(task, Duty::Home | Duty::Hold) {
                    continue;
                }
                self.stationed[u.kind] -= 1;
            }
            if captain.is_some() {
                u.captain = captain;
                u.accomplished = false;
            }
            u.reset(
                task,
                if task == Duty::Hold {
                    grid(u.pos)
                } else {
                    slots[j]
                },
            );
        }
        self.field = Some(w);
        Ok(ids.len())
    }
    pub fn make_group(&mut self, ids: &[u32], group: u8) -> Result<usize, String> {
        let Some(w) = self.field.as_mut() else {
            return Err("未进入战区".into());
        };
        if !(1..=4).contains(&group) {
            return Err("无效编组".into());
        }
        let n = w
            .units
            .iter()
            .filter(|u| !u.red && ids.contains(&u.id))
            .count();
        if n == 0 {
            return Err("请先选择己方单位".into());
        }
        for u in w.units.iter_mut().filter(|u| !u.red) {
            if ids.contains(&u.id) {
                u.group = group;
            } else if u.group == group {
                u.group = 0;
            }
        }
        Ok(n)
    }
    pub fn repair_gate(&mut self) -> Result<(), String> {
        let w = self.field.as_ref().ok_or("尚未进入战区")?;
        if w.defeated || w.hq_damage == 0 {
            return Err("当前无需抢修".into());
        }
        if w.next_repair > w.step {
            return Err("抢修队整备中".into());
        }
        self.pay(REPAIR)?;
        let w = self.field.as_mut().unwrap();
        let amount = w.hq_damage.min(58_000);
        w.hq_damage -= amount;
        w.next_repair = w.step + 20 * HZ;
        w.effect(at(CAMP[0]), Spark::Repair, amount, false);
        self.report(
            Channel::Success,
            HOME,
            "铁湾港 · 抢修完成",
            format!("司令部恢复 {} 点耐久", amount / 100),
        );
        Ok(())
    }
    pub fn field_skill(&mut self, k: usize) -> Result<(), String> {
        let w = self.field.as_mut().ok_or("尚未进入战区")?;
        if k >= 4 || w.defeated {
            return Err("指令不可用".into());
        }
        if w.focus < 100 {
            return Err("交战与占领可积累指挥值".into());
        }
        if w.step < w.buff_until {
            return Err("已有号令生效".into());
        }
        w.focus = 0;
        w.skill = k;
        w.buff_until = w.step + 8 * HZ;
        Ok(())
    }
    pub fn regroup_harbor(&mut self) -> Result<(), String> {
        if !self.field.as_ref().is_some_and(|w| w.defeated) {
            return Err("港区仍在防守".into());
        }
        let reserve = self
            .bunks()
            .saturating_sub(self.enlisted())
            .min(8u32.saturating_sub(self.stationed[0]));
        let mut w = self.field.take().unwrap();
        w.hq_damage = War::hq_cap(self) / 3;
        w.defeated = false;
        w.units.retain(|u| !u.red);
        w.shots.clear();
        w.effects.clear();
        w.next_wave = w.step + 100 * HZ;
        w.hq_hit = 0;
        w.attack_since = 0;
        self.stationed[0] += reserve;
        self.record.trained += reserve;
        w.sync(self);
        self.field = Some(w);
        self.report(
            Channel::Success,
            HOME,
            "铁湾港 · 重整防线",
            format!("征集 {reserve} 名新卫队。阵亡记录保留，100 秒后敌军恢复行动。"),
        );
        Ok(())
    }
    /// Naval and migrated legacy encounters still use the old strategic
    /// clock. Freeze new land fights for the whole time a battle fills the screen.
    pub fn advance_isolated_battle(&mut self, secs: u64, offline: bool) {
        self.advance_core(secs, offline);
        self.sync_field();
    }
    pub fn field_ticks(&mut self, n: u64) {
        if self.field.is_none() {
            return;
        }
        let map = self.shared_terrain();
        for _ in 0..n {
            if self.field.as_ref().unwrap().defeated {
                break;
            }
            if self.field.as_ref().unwrap().step % HZ == HZ - 1 {
                self.advance_core(1, false);
                self.sync_field();
            }
            let mut w = self.field.take().unwrap();
            w.step += 1;
            w.step_world(self, &map);
            self.field = Some(w);
        }
    }
}

impl War {
    pub fn valid(&self, g: &Game) -> bool {
        let cap = Self::hq_cap(g);
        if self.hq_damage > cap
            || self.defeated != (self.hq_damage == cap)
            || self.next_id == 0
            || self.next_id >= u32::MAX - 1000
            || self.skill >= 4
            || self.focus > 100
            || self.enemy_stock > 460
            || self.wave > 10_000_000
            || self.step > 1_000_000_000_000
            || self.objective >= COUNT
            || self.launch >= COUNT
            || self.drops.len() > 80
            || self.shots.len() > 1024
            || self.red_count() > MAX_RED
            || self.units.len() > MAX_RED + g.bunks() as usize
            || g.next_attack != 0
            || g.threat.is_some()
        {
            return false;
        }
        let mut last = 0;
        let mut ranks = [0; 3];
        for u in &self.units {
            if u.kind >= 3
                || u.id <= last
                || u.id >= self.next_id
                || u.hp == 0
                || u.hp > HP[u.kind]
                || u.origin >= COUNT
                || !inside(grid(u.pos))
                || !inside(grid(u.prev))
                || !inside(u.slot)
                || u.group > 4
                || u.captain.is_some_and(|o| {
                    o >= 4 || u.red || u.at_base() || g.marches.iter().any(|m| m.plan.officer == o)
                })
                || u.load.iter().any(|&n| n > 1000)
                || u.work > 10_000
                || u.next > self.step + 100
                || u.route.len() > 6
                || (!u.route.is_empty() && !matches!(u.duty, Duty::Move(_) | Duty::Charge(_)))
                || u.route.iter().any(|p| !inside(p.goal) || !inside(p.slot))
                || match u.duty {
                    Duty::Move(c) | Duty::Charge(c) => u.red || !inside(c),
                    Duty::Take(i) => !(1..COUNT).contains(&i),
                    Duty::Retreat(i) => !u.red || !(1..COUNT).contains(&i),
                    Duty::Assault => !u.red,
                    Duty::Raid(i) | Duty::Collect(i) => u.red || !(1..COUNT).contains(&i),
                    Duty::Reserve => u.red || u.load != [0; 4],
                    _ => u.red,
                }
            {
                return false;
            }
            last = u.id;
            if u.at_base() {
                ranks[u.kind] += 1;
            }
        }
        ranks == g.stationed
            && self.shots.iter().all(|s| {
                s.at > self.step
                    && s.at <= self.step + 3
                    && s.power <= 100_000
                    && inside(grid(s.from))
                    && inside(grid(s.to))
                    && match s.target {
                        Target::Actor(id) => id < self.next_id,
                        Target::Flag(i) => (1..COUNT).contains(&i),
                        Target::Gate => s.red,
                    }
            })
            && self
                .drops
                .iter()
                .all(|c| inside(grid(c.pos)) && c.cargo.iter().all(|v| *v <= 1000))
            && self.posts.iter().all(|p| {
                (-1000..=1000).contains(&p.capture)
                    && p.raiding <= 1000
                    && p.damage < 5_000_000
                    && p.last_hit <= self.step
            })
    }
}
impl War {
    pub fn trace(&self, g: &Game, from: Coord, goal: Cell, push: impl FnMut(Coord)) {
        self.paths.visit(g.terrain(), from, goal, push);
    }
}
