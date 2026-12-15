//! International destinations use a disjoint, append-only range of IDs after
//! the local sites. Existing marches, officers and stockpiles are shared.
use crate::{
    combat::{self, Force},
    game::{Channel, Game, March, Order, Plan, Quote},
    terrain::{Route, roll},
    world::{COUNT, Cargo, HOME, Point, SITES},
};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Passage {
    Tow,
    Current,
}
impl March {
    pub fn can_divert(&self, at: u64) -> bool {
        overseas(self.plan.dest)
            && self.plan.order != Order::Survey
            && self.passage.is_none()
            && self.leg == crate::game::Leg::Out
            && at < self.until
            && self.progress(at as f64) >= 0.25
    }
}
pub const PORTS_N: usize = 12;
pub const END: usize = COUNT + PORTS_N;
pub const LAST: usize = PORTS_N - 1;
pub const fn sea_id(port: usize) -> usize {
    COUNT + port
}
pub const fn overseas(id: usize) -> bool {
    id >= COUNT && id < END
}
pub fn place_name(id: usize) -> &'static str {
    if overseas(id) {
        PORTS[id - COUNT].name
    } else {
        SITES[id].name
    }
}
pub fn activity(p: Plan) -> &'static str {
    if overseas(p.dest) {
        match p.order {
            Order::Claim => "夺港",
            Order::Survey => "侦航",
            Order::Gather => "通商",
            _ => p.order.name(),
        }
    } else {
        p.order.name()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Port {
    pub name: &'static str,
    pub coast: &'static str,
    pub note: &'static str,
    pub pier: Point,
    pub label: Point,
    pub needs: &'static [usize],
    pub rating: u32,
    pub rival: usize,
    pub specialty: usize,
    pub rate: u32,
    pub route: &'static [(i32, i32)],
}

macro_rules! port {
    ($name:expr,$coast:expr,$note:expr,$pier:expr,$label:expr,$requires:expr,$rating:expr,$rival:expr,$res:expr,$rate:expr,$waypoints:expr) => {
        Port {
            name: $name,
            coast: $coast,
            note: $note,
            pier: $pier,
            label: $label,
            needs: &$requires,
            rating: $rating,
            rival: $rival,
            specialty: $res,
            rate: $rate,
            route: &$waypoints,
        }
    };
}
pub const PORTS: [Port; PORTS_N] = [
    port!(
        "铁湾港",
        "西岸 · 母港",
        "各航线在此起航。",
        (517., 543.),
        (464., 457.),
        [],
        0,
        0,
        0,
        0,
        []
    ),
    port!(
        "雾松港",
        "西岸 · 松木集散地",
        "山谷的锯木厂以松木换取粮食。",
        (119., 550.),
        (122., 470.),
        [],
        0,
        2,
        1,
        9,
        [
            (525, 600),
            (477, 652),
            (406, 687),
            (333, 674),
            (232, 651),
            (153, 618),
            (101, 595),
            (97, 570)
        ]
    ),
    port!(
        "金穗湾",
        "南境 · 风车群岛",
        "把钢材交给磨坊，装回新粮。",
        (382., 798.),
        (345., 752.),
        [],
        0,
        2,
        0,
        11,
        [
            (529, 596),
            (486, 659),
            (460, 696),
            (484, 742),
            (450, 763),
            (422, 771),
            (409, 788)
        ]
    ),
    port!(
        "白鲸峡",
        "北极圈 · 冰川海峡",
        "山岭卫队封锁了冰湾北航道。",
        (354., 237.),
        (259., 167.),
        [],
        102,
        2,
        2,
        11,
        [
            (543, 588),
            (642, 589),
            (732, 548),
            (783, 479),
            (728, 382),
            (611, 313),
            (554, 286),
            (522, 251),
            (485, 245),
            (467, 221),
            (438, 221),
            (397, 241)
        ]
    ),
    port!(
        "云桥渡",
        "上游 · 飞瀑峡谷",
        "两山之间的吊桥仍在等候木料。",
        (575., 244.),
        (581., 181.),
        [1],
        0,
        3,
        2,
        13,
        [
            (548, 593),
            (641, 595),
            (726, 558),
            (772, 459),
            (706, 378),
            (611, 313),
            (536, 254)
        ]
    ),
    port!(
        "赤炉港",
        "北岸 · 铸造之城",
        "工团占据了高地工场和深水泊位。",
        (961., 254.),
        (949., 168.),
        [4],
        255,
        1,
        2,
        19,
        [
            (553, 589),
            (679, 584),
            (790, 515),
            (870, 410),
            (940, 342),
            (980, 281)
        ]
    ),
    port!(
        "南帆埠",
        "南境 · 旧商站",
        "夺回这座粮站，打开南方群岛航路。",
        (304., 956.),
        (260., 897.),
        [2],
        168,
        3,
        0,
        16,
        [
            (524, 606),
            (581, 688),
            (561, 769),
            (557, 817),
            (492, 909),
            (397, 956)
        ]
    ),
    port!(
        "琥珀湾",
        "东陲 · 绿洲",
        "沙漠商队愿用燃油交换港口木材。",
        (1191., 382.),
        (1199., 304.),
        [4],
        0,
        1,
        3,
        11,
        [
            (550, 586),
            (700, 572),
            (865, 463),
            (993, 409),
            (1090, 393),
            (1162, 386)
        ]
    ),
    port!(
        "黑砂港",
        "东陲 · 赤砂海岸",
        "岸边的油井决定了东部航路的归属。",
        (1448., 401.),
        (1430., 324.),
        [7],
        338,
        1,
        3,
        17,
        [
            (551, 598),
            (721, 567),
            (919, 477),
            (1053, 450),
            (1207, 456),
            (1333, 458),
            (1421, 429)
        ]
    ),
    port!(
        "珊瑚港",
        "远南 · 雨林商埠",
        "岛民用硬木交换南帆埠的小麦。",
        (969., 734.),
        (967., 676.),
        [6],
        0,
        3,
        1,
        19,
        [(553, 600), (594, 657), (673, 721), (752, 769), (862, 761)]
    ),
    port!(
        "赤潮堡",
        "远南 · 火山要港",
        "疾风旅驻守火山下的古城。",
        (1380., 982.),
        (1320., 772.),
        [9],
        424,
        3,
        3,
        19,
        [
            (553, 600),
            (670, 719),
            (757, 793),
            (841, 834),
            (877, 899),
            (902, 948),
            (908, 1005),
            (953, 1014),
            (1078, 1007),
            (1190, 997),
            (1255, 1012),
            (1327, 1007),
            (1361, 994)
        ]
    ),
    port!(
        "沉星要塞",
        "群海中枢 · 终章",
        "四条航线交汇处，最后一面红帆。",
        (611., 901.),
        (700., 864.),
        [3, 5, 8, 10],
        620,
        0,
        2,
        30,
        [(534, 631), (612, 706), (630, 790), (592, 856), (581, 889)]
    ),
];

impl Port {
    fn tribute(&self, total: u32) -> Cargo {
        let mut cargo = [total / 8; 4];
        cargo[self.specialty] += total - 4 * (total / 8);
        cargo
    }
}
pub static LANES: LazyLock<[Route; PORTS_N]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let mut points = vec![PORTS[0].pier];
        if i != 0 {
            points.extend(PORTS[i].route.iter().map(|&(x, y)| (x as f32, y as f32)));
            points.push(PORTS[i].pier);
        }
        Route::new(points)
    })
});

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Anchor {
    pub joined: bool,
    pub calls: u32,
    pub surveyed: u64,
    pub cooldown: u64,
    #[serde(default)]
    pub reserve: Option<combat::Reserve>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ocean {
    pub ports: [Anchor; PORTS_N],
    pub tickets: u32,
    pub fittings: [u32; 3],
    pub voyages: u32,
    pub supplies: u32,
}
impl Default for Ocean {
    fn default() -> Self {
        let mut ports = [Anchor::default(); PORTS_N];
        ports[0].joined = true;
        Self {
            ports,
            tickets: 0,
            fittings: [0; 3],
            voyages: 0,
            supplies: 0,
        }
    }
}
pub const MODULES: [(&str, &str); 3] = [
    ("轮机舱", "远航单程用时每级减少 10%"),
    ("货运舱", "远航基础载重每级增加 90"),
    ("信号室", "海陆开战时每级获得 1 点气势"),
];
impl Ocean {
    pub fn total(&self) -> usize {
        self.ports[1..].iter().filter(|v| v.joined).count()
    }
    pub fn locked_by(&self, i: usize) -> Option<usize> {
        PORTS[i]
            .needs
            .iter()
            .find(|&&n| !self.ports[n].joined)
            .copied()
    }
    pub fn enemy(&self, i: usize) -> bool {
        !self.ports[i].joined && PORTS[i].rating > 0
    }
    pub fn price(&self, i: usize) -> u32 {
        3 + 3 * self.fittings[i]
    }
    pub fn valid(&self, now: u64) -> bool {
        self.ports[0].joined
            && self.ports[0].calls == 0
            && self.fittings.iter().all(|&n| n <= 3)
            && self.ports.iter().map(|a| u64::from(a.calls)).sum::<u64>() == u64::from(self.voyages)
            && (1..PORTS_N).all(|i| {
                let a = self.ports[i];
                (!a.joined || self.locked_by(i).is_none())
                    && (a.calls == 0 || a.joined)
                    && a.surveyed <= now + 420
                    && a.cooldown <= now + 70
                    && a.reserve.is_none_or(|r| {
                        r.at <= now && self.enemy(i) && r.survivors.iter().all(|&n| n < 1000)
                    })
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wind {
    Fair,
    Calm,
    Mist,
}
impl Wind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fair => "顺风",
            Self::Calm => "平稳",
            Self::Mist => "海雾",
        }
    }
    pub fn factor(self) -> u32 {
        match self {
            Self::Fair => 80,
            Self::Calm => 100,
            Self::Mist => 115,
        }
    }
}

impl Game {
    pub fn wind(&self, i: usize) -> Wind {
        match roll(i as i32, (self.time / 180) as i32, self.seed ^ 0x6ca3) % 4 {
            0 => Wind::Fair,
            1 => Wind::Mist,
            _ => Wind::Calm,
        }
    }
    pub fn sea_orders(&self, i: usize) -> &'static [Order] {
        if i == 0 || self.ocean.locked_by(i).is_some() {
            &[]
        } else if self.ocean.enemy(i) {
            &[Order::Claim, Order::Survey]
        } else {
            &[Order::Gather]
        }
    }
    pub fn divert(&mut self, id: u64, choice: Passage) -> Result<(), String> {
        let m = self
            .marches
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or("该航次已结束")?;
        if !m.can_divert(self.time) {
            return Err("已错过本次海上委托".into());
        }
        let (name, description) = match choice {
            Passage::Current => {
                if self.stores[3] < 8 {
                    return Err("需要额外 8 燃油".into());
                }
                self.stores[3] -= 8;
                m.quote.travel = (m.quote.travel * 7 / 10).max(1);
                ("借助洋流", "消耗 8 燃油，返航时长缩短约 30%")
            }
            Passage::Tow => {
                m.quote.travel += 16;
                ("拖带渔船", "返程增加 16 秒，成功完成任务后多得 1 枚航印")
            }
        };
        m.passage = Some(choice);
        let dest = m.plan.dest;
        self.report(
            Channel::Dispatch,
            dest,
            format!("{} · {name}", place_name(dest)),
            description,
        );
        Ok(())
    }
    pub fn shipyard(&mut self, i: usize) -> Result<(), String> {
        if i >= MODULES.len() || self.ocean.fittings[i] >= 3 {
            return Err("船舱已满级".into());
        }
        let cost = self.ocean.price(i);
        if self.ocean.tickets < cost {
            return Err(format!("还差 {} 枚航印", cost - self.ocean.tickets));
        }
        self.ocean.tickets -= cost;
        self.ocean.fittings[i] += 1;
        self.report(
            Channel::Port,
            HOME,
            format!("{}升级完成", MODULES[i].0),
            MODULES[i].1,
        );
        Ok(())
    }
    pub fn sea_force(&self, i: usize, at: u64) -> Force {
        let port = &PORTS[i];
        if !self.ocean.enemy(i) {
            return Force::new([0; 3], 0);
        }
        let d = port.rating * if self.hard { 13 } else { 10 } / 10;
        let full = combat::muster(d, port.rival);
        let crew = combat::regroup(full, self.ocean.ports[i].reserve, at);
        let power = d * combat::strength(crew) / combat::strength(full).max(1);
        Force::new(
            crew,
            if self.ocean.ports[i].surveyed > at {
                power * 4 / 5
            } else {
                power
            },
        )
    }
    pub fn sea_load(&self, p: Plan) -> u32 {
        let [guards, engineers, trucks] = p.crew;
        let base = 90 + self.ocean.fittings[1] * 90 + guards * 5 + engineers * 23 + trucks * 75;
        base * (100 + 20 * self.levels[8] + 30 * u32::from(p.officer == 1)) / 100
    }
    pub fn exchange_good(&self, i: usize) -> usize {
        match i {
            2 | 6 => 2,
            4 | 5 | 7 | 8 | 10 => 1,
            _ => 0,
        }
    }
    pub fn sea_quote(&self, p: Plan) -> Quote {
        let i = p.dest - COUNT;
        let port = &PORTS[i];
        let leg = 6 + (LANES[i].length() / 34.).ceil() as u32;
        let travel = (leg
            * self.wind(i).factor()
            * (100 - self.ocean.fittings[0] * 10)
            * if p.officer == 3 { 75 } else { 100 }
            / 1_000_000)
            .max(5);
        let work = match p.order {
            Order::Claim => combat::DURATION,
            Order::Survey => 9,
            _ => [14, 36, 85][p.span],
        };
        let work = if p.officer == 2 && !p.order.battle() {
            work * 3 / 4
        } else {
            work
        };
        let [a, b, c] = p.crew;
        let mut cost = [4 + a * 2 + b * 2 + c, 0, 0, 6 + leg / 4 + 2 * c];
        let load = self.sea_load(p);
        let mut haul = [0; 4];
        if p.order == Order::Gather {
            let price = self.trade_goods(i, p.span);
            cost[self.exchange_good(i)] += price;
            haul[port.specialty] = load.min(price * 3 + port.rate * 4);
        } else if p.order == Order::Claim {
            let total = load.min(320 + port.rating);
            haul = port.tribute(total);
        }
        Quote {
            cost,
            travel,
            work,
            load,
            haul,
            defense: self.sea_force(i, self.time + travel as u64).power,
            power: self.power(p),
        }
    }
    pub fn trade_goods(&self, i: usize, span: usize) -> u32 {
        (28 + PORTS[i].rate * 2) * [1, 2, 4][span]
    }
    pub fn check_sea(&self, p: Plan) -> Result<(), &'static str> {
        let i = p.dest - COUNT;
        if self.ocean.locked_by(i).is_some() {
            return Err("航线尚未开通");
        }
        if !self.sea_orders(i).contains(&p.order) {
            return Err("港口状态已变化");
        }
        if p.order == Order::Gather {
            if self.ocean.ports[i].cooldown > self.time {
                return Err("港口正在补货");
            }
            if self.sea_load(p) < self.trade_goods(i, p.span) {
                return Err("载重不足，请增派卡车");
            }
        }
        Ok(())
    }
    pub(crate) fn finish_sea(&mut self, m: &mut March) {
        let i = m.plan.dest - COUNT;
        let port = &PORTS[i];
        m.completed = true;
        if m.plan.order == Order::Survey {
            self.ocean.ports[i].surveyed = self.time + 420;
            self.report(
                Channel::Success,
                m.plan.dest,
                format!("{} · 海图已测绘", port.name),
                "抵达后 7 分钟内守备降低 20%，侦航队返航",
            );
            return;
        }
        let first = !self.ocean.ports[i].joined;
        if first {
            self.ocean.ports[i].joined = true;
            self.ocean.ports[i].reserve = None;
            self.report(
                Channel::Success,
                m.plan.dest,
                format!("{} · 航线开通", port.name),
                format!(
                    "{}每分钟 +{}。首航的 3 枚航印随船返回。",
                    crate::world::GOODS[port.specialty],
                    port.rate
                ),
            );
        }
        if m.plan.order == Order::Gather {
            m.carried = m.quote.haul;
            self.report(
                Channel::Dispatch,
                m.plan.dest,
                format!("{} · 交易完成", port.name),
                format!(
                    "已装载 {} {}，回港后入库",
                    m.carried[port.specialty],
                    crate::world::GOODS[port.specialty]
                ),
            );
        } else {
            let total = self
                .sea_load(m.plan)
                .min(m.quote.load)
                .min(m.quote.haul.iter().sum());
            m.carried = port.tribute(total);
        }
        self.ocean.ports[i].cooldown = self.time + 70;
        if first && i == LAST {
            self.report(
                Channel::Success,
                m.plan.dest,
                "群海通航 · 沉星要塞已解放",
                "所有航线开放。每个港口的额外产量提升 50%。",
            );
        }
    }
    pub(crate) fn land_voyage(&mut self, m: &March, delivered: u32) {
        if !m.completed || m.plan.order == Order::Survey {
            return;
        }
        let i = m.plan.dest - COUNT;
        let count = &mut self.ocean.ports[i].calls;
        let seals = (if *count == 0 { 3 } else { 1 }) + u32::from(m.passage == Some(Passage::Tow));
        *count += 1;
        self.ocean.tickets += seals;
        self.ocean.voyages += 1;
        self.ocean.supplies += delivered;
        self.report(
            Channel::Success,
            m.plan.dest,
            format!("{} · 航印 +{seals}", PORTS[i].name),
            format!("累计通航 {} / 11 港，可在船坞升级船舱", self.ocean.total()),
        );
    }
    pub fn sea_income(&self) -> Cargo {
        let mut rate = [0; 4];
        for (i, s) in self.ocean.ports.iter().enumerate().skip(1) {
            if s.joined {
                let p = &PORTS[i];
                rate[p.specialty] += p.rate;
            }
        }
        if self.ocean.ports[LAST].joined {
            rate = rate.map(|n| n * 3 / 2);
        }
        rate
    }
    pub fn dock_holds(&self, i: usize) -> Option<&March> {
        self.marches.iter().find(|m| m.plan.dest == sea_id(i))
    }
    pub fn initial_port(&self) -> usize {
        (1..PORTS_N)
            .find(|&i| self.dock_holds(i).is_some())
            .or_else(|| {
                (1..PORTS_N)
                    .find(|&i| !self.ocean.ports[i].joined && self.ocean.locked_by(i).is_none())
            })
            .unwrap_or(1)
    }
    /// Check cargo provenance even before the first simulation tick after loading.
    /// A return from an aborted trade may carry only the original exchange goods.
    pub(crate) fn valid_voyage(&self, m: &March) -> bool {
        use crate::game::Leg;
        let p = m.plan;
        let i = p.dest - COUNT;
        if self.ocean.locked_by(i).is_some()
            || m.quote.travel == 0
            || m.quote.work == 0
            || (m.completed && m.leg != Leg::Back)
            || m.quote.load > 100_000
            || m.quote.haul.iter().map(|&n| u64::from(n)).sum::<u64>() > u64::from(m.quote.load)
        {
            return false;
        }
        let port = PORTS[i];
        let joined = self.ocean.ports[i].joined;
        match p.order {
            Order::Survey => self.ocean.enemy(i) && m.passage.is_none() && m.carried == [0; 4],
            Order::Gather => {
                if self.ocean.enemy(i) {
                    return false;
                }
                let price = self.trade_goods(i, p.span);
                let mut expected = [0; 4];
                expected[port.specialty] = m.quote.load.min(price * 3 + port.rate * 4);
                price <= m.quote.load
                    && m.quote.haul == expected
                    && if m.completed {
                        joined && m.carried == expected
                    } else {
                        m.carried == self.manifest(p)
                    }
            }
            Order::Claim => {
                if port.rating == 0 || m.completed != joined {
                    return false;
                }
                if !m.completed {
                    return m.carried == [0; 4];
                }
                let amount = m.carried.iter().map(|&n| u64::from(n)).sum::<u64>();
                if amount == 0 || amount > u64::from(m.quote.load.min(320 + port.rating)) {
                    return false;
                }
                m.carried == port.tribute(amount as u32)
            }
            _ => false,
        }
    }
    pub fn manifest(&self, p: Plan) -> Cargo {
        let mut cargo = [0; 4];
        if overseas(p.dest) && p.order == Order::Gather {
            let i = p.dest - COUNT;
            cargo[self.exchange_good(i)] = self.trade_goods(i, p.span);
        }
        cargo
    }
}
