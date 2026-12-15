//! Deterministic whole-second campaign simulation. No display, timers or filesystem here.
use crate::combat::{self, Front, Kind};
use crate::sea::{END, Ocean, activity, overseas, place_name};
use crate::{
    terrain::{CAMP, Cell, Route, Terrain},
    world::*,
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Side {
    Free,
    Blue,
    Red,
}
impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Self::Free => "中立",
            Self::Blue => "我方",
            Self::Red => "敌方",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Order {
    Gather,
    Claim,
    Raid,
    Survey,
    Guard,
    Relief,
}
impl Order {
    pub fn name(self) -> &'static str {
        match self {
            Self::Gather => "采集",
            Self::Claim => "占领",
            Self::Raid => "掠夺",
            Self::Survey => "侦察",
            Self::Guard => "增援",
            Self::Relief => "救援",
        }
    }
    pub fn battle(self) -> bool {
        matches!(self, Self::Claim | Self::Raid)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Leg {
    Out,
    Work,
    Back,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub dest: usize,
    pub order: Order,
    pub officer: usize,
    pub crew: Crew,
    pub span: usize,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Quote {
    pub power: u32,
    pub defense: u32,
    pub load: u32,
    pub cost: Cargo,
    pub travel: u32,
    pub work: u32,
    pub haul: Cargo,
}
impl Quote {
    pub fn round_trip(&self) -> u64 {
        (self.travel * 2 + self.work) as u64
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct March {
    pub id: u64,
    pub plan: Plan,
    pub quote: Quote,
    pub leg: Leg,
    pub from: u64,
    pub until: u64,
    pub distance: f32,
    pub carried: Cargo,
    pub completed: bool,
    #[serde(default)]
    pub passage: Option<crate::sea::Passage>,
}
impl March {
    pub fn phase(&self) -> &'static str {
        if overseas(self.plan.dest) {
            return match self.leg {
                Leg::Out => "航行中",
                Leg::Back => "返航中",
                Leg::Work => match self.plan.order {
                    Order::Claim => "港口交锋",
                    Order::Survey => "测绘中",
                    _ => "装卸中",
                },
            };
        }
        match self.leg {
            Leg::Out => "行军中",
            Leg::Back => "返航中",
            Leg::Work => match self.plan.order {
                Order::Gather => "采集中",
                Order::Claim => "争夺中",
                Order::Raid => "交战中",
                Order::Survey => "侦察中",
                Order::Guard => "设防中",
                Order::Relief => "卸货中",
            },
        }
    }
    pub fn progress(&self, t: f64) -> f32 {
        ((t - self.from as f64) / (self.until - self.from).max(1) as f64).clamp(0., 1.) as f32
    }
    pub fn position(&self, t: f64) -> f32 {
        match self.leg {
            Leg::Out => self.progress(t),
            Leg::Work => 1.,
            Leg::Back => self.distance * (1. - self.progress(t)),
        }
    }
    pub fn eta(&self) -> u64 {
        self.until
            + match self.leg {
                Leg::Out => (self.quote.travel + self.quote.work) as u64,
                Leg::Work => self.quote.travel as u64,
                Leg::Back => 0,
            }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Holding {
    pub side: Side,
    pub guard: u32,
    pub surveyed_to: u64,
    pub depleted_to: u64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Job {
    pub item: usize,
    pub count: u32,
    pub start: u64,
    pub end: u64,
}
impl Job {
    pub fn progress(&self, t: f64) -> f32 {
        ((t - self.start as f64) / (self.end - self.start).max(1) as f64).clamp(0., 1.) as f32
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Threat {
    #[serde(default = "hostile_hq")]
    pub source: usize,
    pub site: usize,
    pub power: u32,
    pub due: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Channel {
    Port,
    Dispatch,
    Success,
    Warning,
    Battle,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub id: u64,
    pub at: u64,
    pub channel: Channel,
    pub site: usize,
    pub title: String,
    pub line: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Record {
    pub gathered: u32,
    pub raids: u32,
    pub captures: u32,
    pub trained: u32,
    pub defended: u32,
    pub rewards: u32,
    pub won_at: Option<u64>,
    pub delivered: u32,
    pub losses: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    #[serde(default)]
    pub seed: u32,
    #[serde(skip)]
    theater: OnceLock<Arc<Terrain>>,
    #[serde(default = "default_camp")]
    pub camp: [Cell; 7],
    #[serde(deserialize_with = "load_places")]
    pub places: [Holding; COUNT],
    #[serde(default)]
    pub winter: bool,
    #[serde(default)]
    pub rescued: bool,
    pub time: u64,
    pub hard: bool,
    pub stores: Cargo,
    remainders: Cargo,
    pub stationed: Crew,
    pub levels: [u32; FACILITIES],
    pub jobs: [Option<Job>; 3],
    pub marches: Vec<March>,
    pub experience: [u32; 4],
    pub reports: Vec<Report>,
    pub serial: u64,
    pub read_to: u64,
    pub record: Record,
    pub threat: Option<Threat>,
    pub next_attack: u64,
    pub wave: u32,
    #[serde(default)]
    pub front: Front,
    #[serde(default)]
    pub ocean: Ocean,
    #[serde(default)]
    pub field: Option<crate::field::War>,
}

pub const QUESTS: [(&str, &str, Cargo); 7] = [
    (
        "第一批物资",
        "完成一次采集，让车队带回物资",
        [100, 90, 60, 25],
    ),
    (
        "稳固后方",
        "占领任意一处据点，获得持续产出",
        [120, 90, 80, 40],
    ),
    ("补充兵员", "在军营累计整备 5 个单位", [180, 130, 100, 45]),
    ("扩建母港", "将司令部提升至 2 级", [200, 180, 120, 80]),
    ("跨过河谷", "控制石桥镇，打通东岸通道", [220, 200, 180, 90]),
    (
        "铁路枢纽",
        "夺取枫林站，让部队加快行军",
        [280, 210, 200, 120],
    ),
    (
        "重归海湾",
        "同时控制两处枢纽并夺下北境要塞",
        [500, 500, 500, 500],
    ),
];
pub const WINTER_QUESTS: [(&str, &str, Cargo); 7] = [
    (
        "雪中取材",
        "派出一支采集队，带回首批物资",
        [140, 120, 50, 55],
    ),
    (
        "白塔求援",
        "夺取白塔灯台，打通救援路线",
        [220, 170, 75, 100],
    ),
    (
        "重燃灯火",
        "向灯台运送 380 单位物资，恢复供给",
        [80, 100, 240, 90],
    ),
    ("敌后补给", "成功掠夺一处敌方据点", [220, 160, 120, 75]),
    (
        "转动油泵",
        "控制赤岩油田，保障冬季燃油",
        [250, 190, 170, 110],
    ),
    (
        "破冰船坞",
        "控制东岸船坞，接应破冰船队",
        [320, 200, 220, 140],
    ),
    (
        "破晓时刻",
        "完成救援，控制油田和船坞，夺取要塞",
        [600, 600, 600, 600],
    ),
];
pub const RELIEF: Cargo = [180, 120, 0, 80];

fn hostile_hq() -> usize {
    FORT
}
fn default_camp() -> [Cell; 7] {
    CAMP
}
fn holding(i: usize) -> Holding {
    Holding {
        side: match i {
            HOME => Side::Blue,
            4 | 5 | 8 | 9 | 10 | 12 | 14 | 15 | 19 | 20 | 22 | 23 | 25 | 27 | 28 | 29 | 30 => {
                Side::Red
            }
            _ => Side::Free,
        },
        guard: 0,
        surveyed_to: 0,
        depleted_to: 0,
    }
}
fn load_places<'de, D: serde::Deserializer<'de>>(de: D) -> Result<[Holding; COUNT], D::Error> {
    let mut places = Vec::<Holding>::deserialize(de)?;
    if places.len() == 12 {
        places.extend((12..COUNT).map(holding));
    }
    places
        .try_into()
        .map_err(|_| serde::de::Error::custom("invalid site count"))
}
impl Game {
    pub fn terrain(&self) -> &Terrain {
        self.theater
            .get_or_init(|| Arc::new(Terrain::generate(self.seed)))
    }
    pub(crate) fn shared_terrain(&self) -> Arc<Terrain> {
        self.theater
            .get_or_init(|| Arc::new(Terrain::generate(self.seed)))
            .clone()
    }
    pub fn road(&self, i: usize) -> &Route {
        &self.terrain().routes[i]
    }
    pub fn relocate(&mut self, i: usize, target: Cell) -> Result<(), String> {
        if i == 0 || i >= CAMP.len() {
            return Err("司令部是基地的中心".into());
        }
        if !self.terrain().place_ok(target, &self.camp, i) {
            return Err("选择基地范围内的空地，避开其他建筑".into());
        }
        self.camp[i] = target;
        self.report(
            Channel::Port,
            HOME,
            format!("{}迁建完成", PROJECTS[i].name),
            format!("新位置 X{}  Y{}，等级与进度保留", target.0, target.1),
        );
        Ok(())
    }
    pub fn new(hard: bool) -> Self {
        Self::campaign(hard, false)
    }
    pub fn campaign(hard: bool, winter: bool) -> Self {
        Self::with_seed(hard, winter, 0x23ae)
    }
    pub fn with_seed(hard: bool, winter: bool, seed: u32) -> Self {
        let places = std::array::from_fn(holding);
        let mut g = Self {
            seed,
            theater: OnceLock::new(),
            camp: CAMP,
            time: 0,
            hard,
            winter,
            rescued: false,
            stores: if hard {
                [520, 340, 270, 165]
            } else {
                [850, 620, 480, 300]
            },
            remainders: [0; 4],
            stationed: if hard { [11, 6, 4] } else { [16, 8, 5] },
            levels: std::array::from_fn(|i| u32::from(i < STUDY)),
            jobs: [None; 3],
            places,
            marches: vec![],
            experience: [0; 4],
            reports: vec![],
            serial: 0,
            read_to: 0,
            record: Record::default(),
            threat: None,
            next_attack: 0,
            wave: 0,
            front: Front::default(),
            ocean: Ocean::default(),
            field: None,
        };
        if winter {
            g.places[11].side = Side::Red;
            g.report(
                Channel::Port,
                HOME,
                "白塔灯台发来求救信号",
                "海湾封冻，产量暂降 20%。夺回灯台并送达补给以恢复产量。",
            );
        } else {
            g.report(
                Channel::Port,
                HOME,
                "舰队抵达铁湾港",
                "派车队去松溪林场采集。物资回港后，再扩建营地。",
            );
        }
        g.read_to = g.serial;
        g
    }
    pub fn report(
        &mut self,
        channel: Channel,
        site: usize,
        title: impl Into<String>,
        line: impl Into<String>,
    ) {
        self.serial += 1;
        self.reports.insert(
            0,
            Report {
                id: self.serial,
                at: self.time,
                channel,
                site,
                title: title.into(),
                line: line.into(),
            },
        );
        self.reports.truncate(96);
    }
    pub fn unread(&self) -> usize {
        self.reports
            .iter()
            .take_while(|r| r.id > self.read_to)
            .count()
    }
    pub fn owns(&self, site: usize) -> bool {
        self.places[site].side == Side::Blue
    }
    pub fn control(&self) -> usize {
        self.places.iter().filter(|p| p.side == Side::Blue).count() - 1
    }
    pub fn campaign_name(&self) -> &'static str {
        if self.winter {
            "破冰行动"
        } else {
            "潮汐行动"
        }
    }
    pub fn quests(&self) -> &'static [(&'static str, &'static str, Cargo); 7] {
        if self.winter { &WINTER_QUESTS } else { &QUESTS }
    }
    pub fn fort_open(&self) -> bool {
        if self.winter {
            self.rescued && self.owns(4) && self.owns(5)
        } else {
            self.owns(TOWN) && self.owns(STATION)
        }
    }
    pub fn earned(&self, n: usize) -> bool {
        if self.winter {
            return match n {
                0 => self.record.gathered > 0,
                1 => self.owns(11) || self.rescued,
                2 => self.rescued,
                3 => self.record.raids > 0,
                4 => self.owns(4),
                5 => self.owns(5),
                _ => self.owns(FORT),
            };
        }
        match n {
            0 => self.record.gathered > 0,
            1 => self.record.captures > 0,
            2 => self.record.trained >= 5,
            3 => self.levels[0] >= 2,
            4 => self.owns(TOWN),
            5 => self.owns(STATION),
            _ => self.owns(FORT),
        }
    }
    pub fn objective(&self) -> Option<usize> {
        if self.owns(FORT) {
            return None;
        }
        (0..self.quests().len()).find(|&i| !self.earned(i))
    }
    pub(crate) fn reward(&mut self) {
        for (i, (name, _, reward)) in self.quests().iter().enumerate() {
            if self.record.rewards & (1 << i) == 0 && self.earned(i) {
                self.record.rewards |= 1 << i;
                let received = self.deposit(*reward);
                self.report(
                    Channel::Success,
                    HOME,
                    format!("任务完成 · {name}"),
                    receipt(received, *reward),
                );
            }
        }
    }
    pub fn income(&self) -> Cargo {
        let mut rate =
            std::array::from_fn(|i| [9, 8, 6, 4][i] + self.levels[i + 1] * [18, 16, 13, 10][i]);
        for (site, place) in SITES.iter().zip(&self.places) {
            if place.side == Side::Blue {
                for (sum, add) in rate.iter_mut().zip(site.rate) {
                    *sum += add;
                }
            }
        }
        if self.winter && !self.rescued {
            rate = rate.map(|n| n * 4 / 5);
        }
        if self
            .field
            .as_ref()
            .is_some_and(|w| w.gate(self) * 2 < crate::field::War::hq_cap(self))
        {
            rate = rate.map(|v| v * 3 / 4);
        }
        for (n, more) in rate.iter_mut().zip(self.sea_income()) {
            *n += more;
        }
        rate
    }
    pub fn limit(&self) -> u32 {
        1000 + self.levels[5] * 2000
    }
    pub fn bunks(&self) -> u32 {
        40 + self.levels[6] * 35
    }
    pub fn enlisted(&self) -> u32 {
        self.stationed.iter().sum::<u32>()
            + self.marches.iter().flat_map(|m| m.plan.crew).sum::<u32>()
            + self.jobs[2].map_or(0, |j| j.count)
            + self.field.as_ref().map_or(0, |w| w.deployed())
    }
    pub fn lanes(&self) -> usize {
        self.levels[0] as usize + 1
    }
    pub fn free(&self, officer: usize) -> bool {
        self.front.recovery[officer] <= self.time
            && !self
                .field
                .as_ref()
                .is_some_and(|w| w.commander_busy(officer))
            && self.marches.iter().all(|m| m.plan.officer != officer)
    }
    pub fn rank(&self, c: usize) -> u32 {
        1 + (self.experience[c] / 3).min(9)
    }
    pub fn can_pay(&self, cost: Cargo) -> bool {
        self.stores
            .iter()
            .zip(cost)
            .all(|(available, fee)| *available >= fee)
    }
    pub(crate) fn pay(&mut self, cost: Cargo) -> Result<(), String> {
        for (i, fee) in cost.iter().enumerate() {
            if self.stores[i] < *fee {
                return Err(format!("还缺 {} {}", fee - self.stores[i], GOODS[i]));
            }
        }
        for (x, y) in self.stores.iter_mut().zip(cost) {
            *x -= y;
        }
        Ok(())
    }
    pub(crate) fn deposit(&mut self, cargo: Cargo) -> Cargo {
        let capacity = self.limit();
        std::array::from_fn(|i| {
            let n = cargo[i].min(capacity.saturating_sub(self.stores[i]));
            self.stores[i] += n;
            n
        })
    }
    pub fn project_cost(&self, i: usize) -> Cargo {
        let multiplier = 1 + self.levels[i].saturating_sub(u32::from(i < STUDY));
        PROJECTS[i].cost.map(|c| c * multiplier)
    }
    pub fn project_time(&self, i: usize) -> u32 {
        PROJECTS[i].seconds * (1 + self.levels[i].saturating_sub(u32::from(i < STUDY)))
    }
    pub fn project_issue(&self, i: usize) -> Option<&'static str> {
        if self.levels[i] >= PROJECTS[i].max {
            Some("已满级")
        } else if self.jobs[usize::from(i >= STUDY)].is_some() {
            Some("队列忙碌")
        } else if i > 0 && self.levels[i] > self.levels[0] {
            Some("先升司令部")
        } else if !self.can_pay(self.project_cost(i)) {
            Some("物资不足")
        } else {
            None
        }
    }
    pub fn upgrade(&mut self, i: usize) -> Result<(), String> {
        if let Some(reason) = self.project_issue(i) {
            return Err(reason.into());
        }
        self.pay(self.project_cost(i))?;
        let lane = usize::from(i >= STUDY);
        self.jobs[lane] = Some(Job {
            item: i,
            count: 1,
            start: self.time,
            end: self.time + self.project_time(i) as u64,
        });
        self.report(
            Channel::Port,
            HOME,
            format!("{} · {}", ["开工", "立项"][lane], PROJECTS[i].name),
            format!("预计 {} 后完成", duration(self.project_time(i) as u64)),
        );
        Ok(())
    }
    pub fn train_time(&self, unit: usize, count: u32) -> u32 {
        (count * [8, 9, 14][unit] * 10).div_ceil(9 + self.levels[6])
    }
    pub fn train(&mut self, unit: usize, count: u32) -> Result<(), String> {
        if self.jobs[2].is_some() {
            return Err("训练营正在整备".into());
        }
        if count == 0 || count > self.bunks().saturating_sub(self.enlisted()) {
            return Err("请调整数量或扩建训练营".into());
        }
        self.pay(TRAINING[unit].map(|v| v * count))?;
        self.jobs[2] = Some(Job {
            item: unit,
            count,
            start: self.time,
            end: self.time + self.train_time(unit, count) as u64,
        });
        self.report(
            Channel::Port,
            HOME,
            "整备开始",
            format!("{} × {count} 正在集结", UNITS[unit]),
        );
        Ok(())
    }
    pub fn orders(&self, i: usize) -> &'static [Order] {
        use Order::*;
        if overseas(i) {
            return self.sea_orders(i - COUNT);
        }
        if i == HOME {
            return &[];
        }
        match self.places[i].side {
            Side::Free => &[Gather, Claim, Survey],
            Side::Red if i == FORT => &[Claim, Survey],
            Side::Red => &[Raid, Claim, Survey],
            Side::Blue if self.winter && !self.rescued && i == 11 => &[Relief, Guard, Gather],
            Side::Blue => &[Gather, Guard],
        }
    }
    pub fn defense(&self, i: usize) -> u32 {
        self.defense_at(i, self.time)
    }
    fn defense_at(&self, i: usize, at: u64) -> u32 {
        self.site_force(i, at).power
    }
    pub(crate) fn base_rating(&self, i: usize) -> u32 {
        let p = self.places[i];
        if p.side == Side::Blue {
            return 60 + SITES[i].tier * 30 + p.guard + self.levels[11] * 45;
        }
        let mut d = SITES[i].defense;
        if self.hard {
            d = d * 13 / 10;
        }
        if p.side == Side::Red && holding(i).side != Side::Red && !(self.winter && i == 11) {
            d += 45;
        }
        if self.winter && matches!(i, 4 | 5 | FORT) {
            d = d * 6 / 5;
        }
        d
    }
    pub fn recommend(
        &self,
        dest: usize,
        order: Order,
        span: usize,
        preferred: Option<usize>,
    ) -> Plan {
        let favored = match order {
            Order::Claim | Order::Raid => 0,
            Order::Survey => 3,
            Order::Guard => 2,
            Order::Gather | Order::Relief => 1,
        };
        let officer = preferred
            .filter(|&o| self.free(o))
            .or_else(|| self.free(favored).then_some(favored))
            .or_else(|| (0..4).find(|&i| self.free(i)))
            .unwrap_or(favored);
        let mut p = Plan {
            dest,
            order,
            officer,
            crew: [0; 3],
            span,
        };
        let want = match order {
            Order::Gather => [[0, 3, 3], [0, 6, 5], [0, 8, 7]][span],
            Order::Survey => [1, 0, 0],
            Order::Guard => [3, 4, 1],
            Order::Claim if overseas(dest) => [0, 2, 3],
            Order::Claim => [0, 2, 0],
            Order::Raid => [0, 2, 4],
            Order::Relief => [0, 3, if officer == 1 { 4 } else { 5 }],
        };
        for (i, v) in want.iter().enumerate() {
            p.crew[i] = self.stationed[i].min(*v);
        }
        if order.battle() {
            let target = self.quote(p).defense * 13 / 10;
            for k in [0, 1, 2] {
                while p.crew[k] < self.stationed[k] && self.power(p) < target {
                    p.crew[k] += 1;
                }
            }
        }
        if order.battle() {
            // Spend the minimum extra reserves that turn a projected defeat into a win.
            while self.forecast(p).outcome != Some(combat::ResultKind::Win) {
                let Some(k) = (0..2).find(|&k| p.crew[k] < self.stationed[k]) else {
                    break;
                };
                p.crew[k] += 1;
            }
        }
        if p.crew == [0; 3]
            && let Some(i) = self.stationed.iter().position(|&n| n > 0)
        {
            p.crew[i] = 1;
        }
        p
    }
    pub(crate) fn power(&self, p: Plan) -> u32 {
        let [a, b, c] = p.crew;
        let bonus = self.levels[7] * 12
            + u32::from(self.owns(PEAK)) * 10
            + u32::from(p.officer == 0) * 15
            + (self.rank(p.officer) - 1) * 3;
        (a * 10 + b * 5 + c * 2) * (100 + bonus) / 100
    }
    pub fn quote(&self, p: Plan) -> Quote {
        if overseas(p.dest) {
            return self.sea_quote(p);
        }
        let [a, b, c] = p.crew;
        let site = &SITES[p.dest];
        let power = self.power(p);
        let load = (a * 5 + b * 18 + c * 75)
            * (100 + self.levels[8] * 20 + u32::from(p.officer == 1) * 30)
            / 100;
        let len = (self.road(p.dest).length() * 0.44).round() as u32;
        let travel = ((6 + len / 24)
            * (100 - 10 * self.levels[9] - 15 * u32::from(self.owns(STATION)))
            * if p.officer == 3 { 75 } else { 100 }
            / 10000)
            .max(4);
        let work = if p.order.battle() {
            combat::DURATION
        } else {
            (match p.order {
                Order::Gather => GATHER_TIMES[p.span],
                Order::Survey => 9,
                Order::Guard => 12,
                Order::Claim | Order::Raid => unreachable!(),
                Order::Relief => 25,
            }) * if p.officer == 2 { 75 } else { 100 }
                / 100
        };
        let defense = self.defense_at(p.dest, self.time + u64::from(travel));
        let mut cost = [
            2 + a * 2 + b * 2 + c,
            0,
            0,
            2 + len / 95 + c * 2 + (a + b) / 5 + if self.winter { 8 } else { 0 },
        ];
        if p.order == Order::Relief {
            for i in 0..4 {
                cost[i] += RELIEF[i];
            }
        }
        let mut haul = [0; 4];
        match p.order {
            Order::Gather => {
                let available =
                    (140 + 20 * site.tier + b * 25) * (100 + 15 * self.levels[10]) / 100;
                haul[site.resource] = available.min(load) * [1, 2, 5][p.span];
            }
            Order::Raid | Order::Claim => {
                let amt = if p.order == Order::Raid {
                    load.min(300 + site.tier * 85)
                } else {
                    load.min(90 + site.tier * 35)
                };
                haul = [amt / 6; 4];
                haul[site.resource] += amt - 4 * (amt / 6);
            }
            _ => {}
        }
        Quote {
            power,
            defense,
            load,
            cost,
            travel,
            work,
            haul,
        }
    }
    pub fn check(&self, p: Plan) -> Result<(), &'static str> {
        if p.dest >= END || p.officer >= 4 || p.span >= 3 {
            return Err("编队信息无效");
        }
        if p.crew.iter().zip(self.stationed).any(|(x, y)| *x > y) {
            return Err("待命单位不足");
        }
        if overseas(p.dest) {
            self.check_sea(p)?;
        }
        if !self.orders(p.dest).contains(&p.order) {
            return Err("据点状态已变更");
        }
        if self.live_at(p.dest).is_some() {
            return Err("据点正在交锋");
        }
        if !self.land_plan(p) && self.marches.len() >= self.lanes() {
            return Err("队列已满，升级司令部可扩编");
        }
        if self.marches.iter().any(|m| m.plan.dest == p.dest) {
            return Err("请等待该处队伍回港");
        }
        if self.front.recovery[p.officer] > self.time {
            return Err("指挥官仍在休整");
        }
        if !self.free(p.officer) {
            return Err("这名指挥官正在外勤");
        }
        if p.crew == [0; 3] {
            return Err("至少派出一个单位");
        }
        if p.order.battle() && p.crew[0] == 0 && p.crew[1] == 0 {
            return Err("参战需派出卫队或工兵");
        }
        if p.dest == FORT && p.order == Order::Claim && !self.fort_open() {
            return Err(if self.winter {
                "需完成救援并控制油田与船坞"
            } else {
                "先占领石桥镇和枫林站"
            });
        }
        if p.order == Order::Relief && self.quote(p).load < 380 {
            return Err("需要 380 载重，增加卡车或换将");
        }
        if p.order == Order::Gather
            && p.dest < COUNT
            && self
                .field
                .as_ref()
                .is_some_and(|w| w.posts[p.dest].exhausted > w.step)
        {
            return Err("资源正在恢复");
        }
        if p.order == Order::Raid && self.places[p.dest].depleted_to > self.time {
            return Err("对方仓库正在补货");
        }
        if p.order == Order::Guard && self.places[p.dest].guard >= 240 {
            return Err("据点增援已满");
        }
        if !self.can_pay(self.quote(p).cost) {
            return Err(if overseas(p.dest) {
                "远航补给或货物不足"
            } else if p.order == Order::Relief {
                "救援物资不足"
            } else {
                "粮食或燃油不足"
            });
        }
        Ok(())
    }
    pub fn dispatch(&mut self, p: Plan) -> Result<(), String> {
        self.check(p)?;
        if self.land_plan(p) {
            return self.launch_field(p);
        }
        let q = self.quote(p);
        self.pay(q.cost)?;
        for (n, take) in self.stationed.iter_mut().zip(p.crew) {
            *n -= take;
        }
        self.report(
            Channel::Dispatch,
            p.dest,
            format!("{}出发 · {}", OFFICERS[p.officer], activity(p)),
            format!(
                "前往{}，预计 {} 后回港",
                place_name(p.dest),
                duration(q.round_trip())
            ),
        );
        self.marches.push(March {
            id: self.serial,
            plan: p,
            quote: q,
            leg: Leg::Out,
            from: self.time,
            until: self.time + q.travel as u64,
            distance: 1.,
            carried: if p.order == Order::Relief {
                RELIEF
            } else {
                self.manifest(p)
            },
            completed: false,
            passage: None,
        });
        self.sync_field();
        Ok(())
    }
    pub fn recall(&mut self, id: u64) -> Result<(), String> {
        if self.front.live.iter().any(|b| b.id == id) {
            return self.withdraw(id);
        }
        let m = self
            .marches
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or("车队已到港")?;
        if m.leg == Leg::Back {
            return Err("车队已在返程".into());
        }
        m.distance = m.position(self.time as f64);
        if !overseas(m.plan.dest) && m.plan.order == Order::Gather && m.leg == Leg::Work {
            m.carried = m
                .quote
                .haul
                .map(|v| ((v as u64) * (self.time - m.from) / (m.until - m.from)) as u32);
        }
        m.leg = Leg::Back;
        m.from = self.time;
        m.until = self.time + ((m.distance * m.quote.travel as f32).ceil() as u64).max(1);
        let dest = m.plan.dest;
        self.report(
            Channel::Dispatch,
            dest,
            "撤回指令已收到",
            format!("{}提前返航，已消耗的补给不退还", place_name(dest)),
        );
        Ok(())
    }

    pub(crate) fn finish_action(&mut self, m: &mut March) {
        let p = m.plan;
        let i = p.dest;
        if overseas(i) {
            self.finish_sea(m);
            return;
        }
        let site = &SITES[i];
        let valid = self.orders(i).contains(&p.order)
            && (i != FORT || p.order != Order::Claim || self.fort_open());
        if !valid
            || (p.order == Order::Gather
                && self
                    .field
                    .as_ref()
                    .is_some_and(|w| w.posts[i].exhausted > w.step))
        {
            self.report(
                Channel::Warning,
                i,
                format!("{} · 局势改变", site.name),
                "目标或通路已易手，车队停止作业并安全返航",
            );
            return;
        }
        match p.order {
            Order::Relief => {
                m.carried = [0; 4];
                self.rescued = true;
                self.report(
                    Channel::Success,
                    i,
                    "灯塔重新亮起",
                    "救援抵达。海湾航道恢复，所有产地恢复正常产量。",
                );
            }
            Order::Survey => {
                self.places[i].surveyed_to = self.time + 420;
                self.report(
                    Channel::Success,
                    i,
                    format!("{} · 侦察完毕", site.name),
                    format!("掌握地形，7 分钟内守备下降 20% 至 {}", self.defense(i)),
                );
            }
            Order::Guard => {
                let place = &mut self.places[i];
                place.guard = (place.guard + m.quote.power).min(240);
                self.report(
                    Channel::Success,
                    i,
                    format!("{} · 增援到位", site.name),
                    format!("工事加固，当前守备 {}", self.defense(i)),
                );
            }
            Order::Gather => {
                m.carried = m.quote.haul;
                self.report(
                    Channel::Dispatch,
                    i,
                    format!("{} · 采集完成", site.name),
                    format!(
                        "已装载 {} {}，正在返航",
                        m.carried[site.resource], GOODS[site.resource]
                    ),
                );
            }
            Order::Claim | Order::Raid => {
                // Only a winning battle with survivors can enter this branch.
                let available = self.quote(m.plan).load.min(m.quote.haul.iter().sum());
                m.carried = [available / 6; 4];
                m.carried[site.resource] += available - 4 * (available / 6);
                if p.order == Order::Claim {
                    self.places[i] = Holding {
                        side: Side::Blue,
                        guard: 0,
                        surveyed_to: 0,
                        depleted_to: 0,
                    };
                    self.record.captures += 1;
                    if self.field.is_none() && self.next_attack == 0 {
                        self.next_attack = self.time + if self.hard { 140 } else { 240 };
                    }
                    if i == FORT {
                        self.record.won_at = Some(self.time);
                        self.threat = None;
                        self.report(
                            Channel::Success,
                            FORT,
                            "海湾归航",
                            "北境要塞已归我方。反攻停止，可以继续发展。",
                        );
                    }
                } else {
                    self.places[i].depleted_to = self.time + 210;
                    self.record.raids += 1;
                    if let Some(threat) = &mut self.threat {
                        threat.power = threat.power.saturating_sub(25).max(60);
                    }
                }
            }
        }
        m.completed = true;
    }
    fn finish_leg(&mut self, index: usize) {
        let mut m = self.marches.remove(index);
        let i = m.plan.dest;
        let name = place_name(i);
        match m.leg {
            Leg::Out => {
                m.leg = Leg::Work;
                m.from = self.time;
                m.until = self.time + m.quote.work as u64;
                if m.plan.order.battle() {
                    self.begin_encounter(&mut m);
                }
            }
            Leg::Work => {
                // A pre-1.2 save may contain an already-arrived march without a battle.
                if m.plan.order.battle() {
                    self.begin_encounter(&mut m);
                    self.marches.insert(index, m);
                    return;
                }
                self.finish_action(&mut m);
                m.leg = Leg::Back;
                m.from = self.time;
                m.until = self.time + m.quote.travel as u64;
            }
            Leg::Back => {
                for (n, back) in self.stationed.iter_mut().zip(m.plan.crew) {
                    *n += back;
                }
                let receipt = if m.carried != [0; 4] {
                    let received = self.deposit(m.carried);
                    if overseas(i) {
                        self.land_voyage(&m, received.iter().sum());
                    }
                    if m.plan.order != Order::Relief && (!overseas(i) || m.completed) {
                        self.record.delivered += received.iter().sum::<u32>();
                    }
                    if m.plan.order == Order::Gather && !overseas(i) {
                        self.record.gathered += 1;
                    }
                    receipt(received, m.carried)
                } else {
                    format!(
                        "归队 {} 个单位，已在铁湾港待命",
                        m.plan.crew.iter().sum::<u32>()
                    )
                };
                let c = m.plan.officer;
                if m.completed {
                    self.experience[c] = (self.experience[c] + 1).min(27);
                }
                self.report(
                    Channel::Success,
                    i,
                    format!("{} · {}回港", name, OFFICERS[c]),
                    receipt,
                );
                return;
            }
        }
        self.marches.insert(index, m);
    }
    pub fn enemy_power(&self) -> u32 {
        let base = (if self.hard { 165 } else { 110 })
            + self.wave.min(10) * 15
            + if self.winter { 40 } else { 0 };
        let disrupted = self
            .places
            .iter()
            .filter(|p| p.side == Side::Red && p.depleted_to > self.time)
            .count();
        base.saturating_sub(disrupted as u32 * 25).max(60)
    }
    fn advance_front(&mut self) {
        if self.owns(FORT) || self.next_attack == 0 {
            return;
        }
        if let Some(t) = self.threat {
            if t.due > self.time {
                return;
            }
            self.begin_defense(t);
            self.threat = None;
            self.next_attack = self.time + if self.hard { 110 } else { 195 };
        } else if self.next_attack <= self.time {
            // The rival prefers weak, valuable targets and rotates among equal priorities.
            let target = (1..COUNT).filter(|&i| self.owns(i)).min_by_key(|&i| {
                (self.defense(i) + ((i as u32 * 17 + self.wave.wrapping_mul(23)) % 51))
                    .saturating_sub(SITES[i].tier * 12)
            });
            let Some(i) = target else {
                self.next_attack = self.time + 90;
                return;
            };
            let power = self.enemy_power();
            let due = self.time + if self.hard { 90 } else { 135 };
            self.wave += 1;
            let source = (1..COUNT)
                .filter(|&j| self.places[j].side == Side::Red)
                .min_by_key(|&j| distance(self.road(j).at(), self.road(i).at()) as u32)
                .unwrap_or(FORT);
            self.threat = Some(Threat {
                source,
                site: i,
                power,
                due,
            });
            self.report(
                Channel::Warning,
                i,
                format!("{} · 敌军逼近", SITES[i].name),
                format!(
                    "战力 {power}，{} 后抵达。请及时增援。",
                    duration(due - self.time)
                ),
            );
        }
    }

    /// Integrate production exactly between state transitions. Arrival, production,
    /// construction and counter-attacks share a stable order even after sleeping.
    pub fn advance(&mut self, seconds: u64, offline: bool) {
        if self.field.is_some() && !offline {
            self.field_ticks(seconds * crate::field::HZ);
        } else {
            self.advance_core(seconds, offline);
            self.sync_field();
        }
    }
    pub(crate) fn advance_core(&mut self, seconds: u64, offline: bool) {
        if seconds == 0 {
            return;
        }
        let before_contact = self.next_attack == 0;
        if offline {
            for b in &mut self.front.live {
                if b.kind == Kind::Defend {
                    b.start += seconds;
                    b.next += seconds;
                }
            }
        }
        if offline && self.next_attack > 0 {
            self.next_attack += seconds;
            if let Some(t) = &mut self.threat {
                t.due += seconds;
            }
        }
        let end = self.time + seconds;
        while self.time < end {
            let mut next = end;
            for j in self.jobs.iter().flatten() {
                next = next.min(j.end);
            }
            for m in &self.marches {
                next = next.min(m.until);
            }
            for b in &self.front.live {
                next = next.min(b.next);
            }
            if !offline && !self.owns(FORT) && self.next_attack > 0 {
                next = next.min(self.threat.map_or(self.next_attack, |t| t.due));
            }
            let delta = next.saturating_sub(self.time);
            let capacity = self.limit();
            for (i, rate) in self.income().iter().enumerate() {
                let amount = self.remainders[i] as u64 + *rate as u64 * delta;
                self.stores[i] = (self.stores[i] as u64 + amount / 60).min(capacity as u64) as u32;
                self.remainders[i] = (amount % 60) as u32;
            }
            self.time = next;
            for lane in 0..3 {
                if let Some(j) = self.jobs[lane]
                    && j.end == next
                {
                    self.jobs[lane] = None;
                    if lane == 2 {
                        self.stationed[j.item] += j.count;
                        self.record.trained += j.count;
                        self.report(
                            Channel::Success,
                            HOME,
                            "整备完成",
                            format!("{} × {} 已编入港口驻军", UNITS[j.item], j.count),
                        );
                    } else {
                        self.levels[j.item] += 1;
                        let item = &PROJECTS[j.item];
                        self.report(
                            Channel::Success,
                            HOME,
                            format!("{}达到 Lv.{}", item.name, self.levels[j.item]),
                            item.detail,
                        );
                    }
                }
            }
            self.advance_battles();
            for i in (0..self.marches.len()).rev() {
                if self.marches[i].until == next {
                    self.finish_leg(i);
                }
            }
            if !offline && self.field.is_none() {
                self.advance_front();
            }
            self.reward();
        }
        if offline && before_contact && self.next_attack > 0 && self.threat.is_none() {
            self.next_attack = self.time + if self.hard { 140 } else { 240 };
        }
    }

    pub fn validate(&self) -> bool {
        let sane = self.time < 100_000_000_000
            && self.serial < 100_000_000_000
            && self
                .levels
                .iter()
                .zip(&PROJECTS)
                .enumerate()
                .all(|(i, (&v, p))| v <= p.max && (i >= STUDY || v > 0))
            && self.camp[0] == CAMP[0]
            && self.camp.iter().copied().all(crate::terrain::inside)
            && self.owns(HOME)
            && self.record.won_at.is_some() == self.owns(FORT)
            && self.places.iter().all(|p| p.guard <= 240)
            && self.experience.iter().all(|&v| v <= 27)
            && self.remainders.iter().all(|&v| v < 60)
            && self.stores.iter().all(|&v| v <= self.limit())
            && self.stationed.iter().all(|&n| n <= self.bunks())
            && self.marches.len() <= self.lanes()
            && self.reports.len() <= 96
            && self.reports.iter().all(|r| {
                r.site < END
                    && r.site != COUNT
                    && r.at <= self.time
                    && !r.title.contains('\n')
                    && !r.line.contains('\n')
            })
            && self.threat.is_none_or(|t| {
                t.source < COUNT
                    && t.site > 0
                    && t.site < COUNT
                    && self.owns(t.site)
                    && t.due > self.time
            })
            && (self.next_attack == 0
                || self.threat.is_some()
                || self.owns(FORT)
                || self.next_attack > self.time);
        if !sane {
            return false;
        }
        for (lane, job) in self.jobs.iter().enumerate() {
            if let Some(j) = job
                && (j.start > self.time
                    || j.end <= self.time
                    || j.end > self.time + 86400
                    || j.count > self.bunks()
                    || match lane {
                        0 => j.item >= STUDY,
                        1 => !(STUDY..FACILITIES).contains(&j.item),
                        _ => j.item >= 3,
                    })
            {
                return false;
            }
        }
        let mut busy = [false; 4];
        let mut visited = [false; END];
        for m in &self.marches {
            let p = m.plan;
            if !(1..END).contains(&p.dest)
                || p.dest == COUNT
                || visited[p.dest]
                || p.officer >= 4
                || busy[p.officer]
                || p.span >= 3
                || p.crew.iter().any(|v| *v > self.bunks())
                || m.from > self.time
                || m.until <= self.time
                || m.until > self.time + 86400
                || m.quote.travel > 3600
                || m.quote.work > 3600
                || !(0.0..=1.0).contains(&m.distance)
                || if overseas(p.dest) {
                    !self.valid_voyage(m)
                } else {
                    m.passage.is_some()
                }
            {
                return false;
            }
            busy[p.officer] = true;
            visited[p.dest] = true;
        }
        self.enlisted() <= self.bunks()
            && self.validate_battles()
            && self.ocean.valid(self.time)
            && self.field.as_ref().is_none_or(|w| w.valid(self))
    }
}

fn receipt(actual: Cargo, planned: Cargo) -> String {
    if actual == [0; 4] {
        return "仓库已满，未能入库".into();
    }
    let mut text = cargo_text(actual);
    if actual != planned {
        text.push_str("（部分满仓）");
    }
    text
}
