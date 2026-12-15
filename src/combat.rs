//! A deterministic, simultaneous-round board-game combat model.
//! Each pip is one hundredth of a hit point. No floating point and no wall time
//! participate in adjudication. Animation only consumes the immutable round log.
use crate::{terrain::roll, world::Crew};
use serde::{Deserialize, Serialize};

pub const HP: Crew = [10_000, 8_000, 14_000];
pub const MAX_ROUNDS: usize = 10;
pub const INTERVAL: u64 = 2;
pub const SIGNATURES: [(&str, &str); 4] = [
    ("领航号令", "本轮伤害 +45%，士气 +6"),
    ("全员协防", "本轮所受伤害减少 58%，士气 +12"),
    ("应急整修", "修复幸存单位，并减伤 25%"),
    ("电台干扰", "敌军士气 −16，本轮伤害 +15%"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Field {
    #[default]
    Legacy,
    Valley,
    Snow,
    Port,
    Dunes,
    Jungle,
    Rail,
}
impl Field {
    pub fn place(site: usize, winter: bool) -> Self {
        use crate::{
            sea::overseas,
            world::{COUNT, SITES},
        };
        if overseas(site) {
            return match site - COUNT {
                3 => Self::Snow,
                4 | 11 => Self::Rail,
                7 | 8 => Self::Dunes,
                9 | 10 => Self::Jungle,
                _ => Self::Port,
            };
        }
        if winter {
            return Self::Snow;
        }
        match SITES[site].card {
            4 | 5 | 11 => Self::Port,
            6 | 8 | 10 => Self::Rail,
            _ => Self::Valley,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Valley | Self::Legacy => "暮色山谷",
            Self::Snow => "雪线平原",
            Self::Port => "港口栈桥",
            Self::Dunes => "赤砂丘陵",
            Self::Jungle => "火山密林",
            Self::Rail => "夜雨车站",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perk {
    Spirit(u32),
    Cover(u32),
    Momentum(u32),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening {
    pub name: &'static str,
    pub tactic: Move,
    pub bonus: Perk,
}
impl Opening {
    pub fn detail(self) -> String {
        let effect = match self.bonus {
            Perk::Spirit(n) => format!("士气 +{n}"),
            Perk::Cover(n) => format!("减伤 {n}%"),
            Perk::Momentum(n) => format!("增伤 {n}%"),
        };
        format!("{}  ·  {}{effect}", self.name, self.tactic.name())
    }
}
impl Field {
    /// The window belongs to the field, so a matching move benefits either side.
    pub fn opening(self) -> Option<Opening> {
        use Move::*;
        use Perk::*;
        let (name, tactic, bonus) = match self {
            Self::Legacy => return None,
            Self::Valley => ("山谷回声", Push, Spirit(9)),
            Self::Snow => ("背风坡", Brace, Cover(25)),
            Self::Port => ("补给靠岸", Feint, Spirit(10)),
            Self::Dunes => ("风沙暂歇", Push, Momentum(20)),
            Self::Jungle => ("树荫掩护", Feint, Cover(23)),
            Self::Rail => ("信号亮起", Brace, Momentum(20)),
        };
        Some(Opening {
            name,
            tactic,
            bonus,
        })
    }
}
pub const DURATION: u32 = (MAX_ROUNDS as u64 * INTERVAL) as u32;
pub const ADVERSARIES: [&str; 4] = ["赫尔曼", "维拉", "灰松", "纪隼"];
pub const FLAGS: [&str; 4] = ["红帆军", "赤潮工团", "山岭卫队", "疾风旅"];
pub fn headcount(c: Crew) -> u32 {
    c.iter().sum()
}
pub fn strength(c: Crew) -> u32 {
    c[0] * 10 + c[1] * 5 + c[2] * 2
}
pub fn difference(c: Crew, d: Crew) -> Crew {
    std::array::from_fn(|i| c[i].saturating_sub(d[i]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    Push,
    Brace,
    Feint,
}
impl Move {
    pub const ALL: [Self; 3] = [Self::Push, Self::Brace, Self::Feint];
    pub fn name(self) -> &'static str {
        match self {
            Self::Push => "突进",
            Self::Brace => "固守",
            Self::Feint => "牵制",
        }
    }
    pub fn counter(self) -> Self {
        match self {
            Self::Push => Self::Brace,
            Self::Brace => Self::Feint,
            Self::Feint => Self::Push,
        }
    }
    pub fn beats(self, other: Self) -> bool {
        self == other.counter()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Claim,
    Raid,
    Defend,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Claim => "占领战",
            Self::Raid => "掠夺战",
            Self::Defend => "守卫战",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResultKind {
    Win,
    Loss,
    Withdraw,
    Draw,
}
impl ResultKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Win => "我方胜利",
            Self::Loss => "我方战败",
            Self::Withdraw => "主动撤离",
            Self::Draw => "双方覆没",
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Force {
    pub start: Crew,
    pub hp: Crew,
    pub power: u32,
    pub morale: u32,
}
impl Force {
    pub fn new(crew: Crew, power: u32) -> Self {
        Self {
            start: crew,
            hp: std::array::from_fn(|i| crew[i] * HP[i]),
            power,
            morale: 100,
        }
    }
    pub fn alive(self) -> Crew {
        std::array::from_fn(|i| self.hp[i].div_ceil(HP[i]))
    }
    pub fn dead(self) -> Crew {
        difference(self.start, self.alive())
    }
    pub fn capacity(self) -> u32 {
        self.start.into_iter().zip(HP).map(|(n, h)| n * h).sum()
    }
    pub fn left(self) -> u32 {
        headcount(self.hp)
    }
    pub fn remaining_bp(self) -> u32 {
        ratio(self.left(), 10_000, self.capacity().max(1))
    }
    fn current(self) -> u32 {
        let weight = |h: Crew| h[0] as u64 * 280 + h[1] as u64 * 175 + h[2] as u64 * 40;
        let full = weight(std::array::from_fn(|i| self.start[i] * HP[i]));
        if full == 0 || self.left() == 0 {
            return 0;
        }
        ((weight(self.hp) * self.power as u64 / full) as u32).max(1)
    }
    fn pressure(self) -> u32 {
        ratio(self.current(), 65 + self.morale * 35 / 100, 100)
    }
    fn fighters(self) -> u32 {
        let [a, b, _] = self.alive();
        a + b
    }
    fn broken(self) -> bool {
        self.fighters() == 0 || self.morale <= 15 || self.remaining_bp() <= 1500
    }
    fn apply(&mut self, incoming: u32, distribution: Crew, shock: u32) -> Crew {
        let original = self.hp;
        let mut budget = incoming.min(self.left());
        // Re-distribute excess when a formation is exhausted. Integer remainders
        // go to the largest remaining weight. A point is never lost or applied twice.
        while budget > 0 {
            let weights: Crew = std::array::from_fn(|i| self.hp[i] * distribution[i]);
            let sum = headcount(weights);
            if sum == 0 {
                break;
            }
            let old = budget;
            for (i, w) in weights.iter().enumerate() {
                let part = ratio(old, *w, sum).min(self.hp[i]);
                self.hp[i] -= part;
                budget -= part;
            }
            if budget == old {
                let biggest = weights.iter().enumerate().max_by_key(|t| *t.1).unwrap().0;
                let rem = budget.min(self.hp[biggest]);
                self.hp[biggest] -= rem;
                budget -= rem;
            }
        }
        let applied = difference(original, self.hp);
        let lost = ratio(headcount(applied), 78, self.capacity().max(1));
        self.morale = if self.left() == 0 {
            0
        } else {
            self.morale.saturating_sub(3 + lost + shock)
        };
        applied
    }
}
fn ratio(n: u32, factor: u32, d: u32) -> u32 {
    ((n as u64 * factor as u64) / d as u64).min(u32::MAX as u64) as u32
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Round {
    pub orders: [Move; 2],
    /// Per-target damage. Index 0 is the blue side taking damage.
    pub damage: [Crew; 2],
    pub fallen: [Crew; 2],
    pub after: [Force; 2],
    pub rallied: bool,
    #[serde(default)]
    pub opening: bool,
    #[serde(default)]
    pub focus: u8,
    #[serde(default)]
    pub special: bool,
    #[serde(default)]
    pub restored: Crew,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Battle {
    pub id: u64,
    pub site: usize,
    pub kind: Kind,
    pub officer: usize,
    pub rival: usize,
    pub seed: u32,
    pub start: u64,
    pub next: u64,
    pub line: [Force; 2],
    pub choice: Option<Move>,
    pub rally: bool,
    pub rallied: bool,
    pub rounds: Vec<Round>,
    #[serde(default)]
    pub focus: u8,
    #[serde(default)]
    pub special: bool,
    #[serde(default)]
    pub field: Field,
    pub outcome: Option<ResultKind>,
    pub log_id: u64,
    pub cargo: [u32; 4],
}
impl Battle {
    pub fn new(
        id: u64,
        site: usize,
        kind: Kind,
        officer: usize,
        rival: usize,
        seed: u32,
        line: [Force; 2],
    ) -> Self {
        Self {
            id,
            site,
            kind,
            officer,
            rival,
            seed,
            start: 0,
            next: INTERVAL,
            line,
            choice: None,
            rally: false,
            rallied: false,
            rounds: Vec::new(),
            focus: 0,
            special: false,
            field: Field::Legacy,
            outcome: None,
            log_id: 0,
            cargo: [0; 4],
        }
    }
    pub fn queue_signal(&mut self) -> Result<(), String> {
        if self.outcome.is_some() {
            return Err("战斗已结束".into());
        }
        if self.focus != 3 {
            return Err("集满三格气势后可发动特技".into());
        }
        if self.special {
            return Err("本轮已下达特技指令".into());
        }
        self.special = true;
        Ok(())
    }
    pub fn queue_rally(&mut self) -> Result<(), String> {
        if self.outcome.is_some() {
            return Err("战斗已结束".into());
        }
        if self.rallied || self.rally {
            return Err("本场已使用鼓舞".into());
        }
        self.rally = true;
        Ok(())
    }
    pub fn begin(&mut self, t: u64) {
        self.start = t;
        self.next = t + INTERVAL;
    }
    pub fn initial(&self) -> [Force; 2] {
        self.line.map(|f| Force::new(f.start, f.power))
    }
    pub fn intent(&self) -> Move {
        let k = self.rounds.len();
        let v = roll(self.site as i32, k as i32, self.seed) % 100;
        if let Some(last) = self.rounds.last()
            && v < 34
        {
            return last.orders[0].counter();
        }
        if self.line[1].morale < 45 && v < 70 {
            return Move::Brace;
        }
        match self.rival {
            0 if v < 48 => Move::Push,
            1 if v < 43 => Move::Feint,
            2 if v < 55 => Move::Brace,
            _ => Move::ALL[(v as usize + k + self.rival) % 3],
        }
    }
    pub fn commander(&self) -> Move {
        if let Some(m) = self.choice {
            return m;
        }
        if self.line[0].morale < 48 {
            return Move::Brace;
        }
        let k = self.rounds.len();
        if let Some(last) = self.rounds.last()
            && k % 3 == 1
        {
            return last.orders[1].counter();
        }
        Move::ALL[(k + self.officer + self.site) % 3]
    }
    fn hit(&self, target: usize, orders: [Move; 2], boost: bool) -> (u32, Crew, u32) {
        let attack = self.line[1 - target];
        let defense = self.line[target];
        if attack.left() == 0 || defense.left() == 0 {
            return (0, [0; 3], 0);
        }
        let a = orders[1 - target];
        let b = orders[target];
        let turn = self.rounds.len() as i32;
        let tempo = match a {
            Move::Push => 117,
            Move::Brace => 87,
            Move::Feint => 99,
        };
        let ward = match b {
            Move::Push => 109,
            Move::Brace => 79,
            Move::Feint => 98,
        };
        let edge = if a.beats(b) {
            140
        } else if b.beats(a) {
            73
        } else {
            100
        };
        let jitter = 95 + roll(turn, target as i32, self.seed ^ 0x9c18) % 11;
        let defense_boost = if target == 0 && boost { 65 } else { 100 };
        let ratio_bp = ratio(attack.pressure(), 10000, defense.power.max(1)).min(140000);
        let total = defense.capacity() as u128
            * ratio_bp as u128
            * tempo
            * ward
            * edge
            * jitter as u128
            * defense_boost;
        let budget = (total / (10000 * 100u128.pow(5) * 9)).min(defense.left() as u128) as u32;
        let distribution = match a {
            Move::Push => [175, 78, 36],
            Move::Brace => [120, 112, 58],
            Move::Feint => [82, 153, 130],
        };
        (budget.max(1), distribution, if a.beats(b) { 4 } else { 0 })
    }
    pub fn opportunity(&self) -> Option<Opening> {
        if self.outcome.is_none() && self.rounds.len() % 3 == 2 {
            self.field.opening()
        } else {
            None
        }
    }
    pub fn tick(&mut self) {
        if self.outcome.is_some() {
            return;
        }
        let orders = [self.commander(), self.intent()];
        let boost = self.rally && !self.rallied;
        if boost {
            self.line[0].morale = (self.line[0].morale + 22).min(100);
            self.rallied = true;
        }
        self.rally = false;
        let special = self.special && self.focus == 3;
        self.special = false;
        let mut restored = [0; 3];
        if special {
            self.focus = 0;
            let us = &mut self.line[0];
            match self.officer {
                0 => us.morale = (us.morale + 6).min(100),
                1 => us.morale = (us.morale + 12).min(100),
                2 => {
                    let remaining = us.alive();
                    for i in 0..3 {
                        restored[i] = remaining[i] * HP[i] - us.hp[i];
                        us.hp[i] += restored[i];
                    }
                }
                _ => self.line[1].morale = self.line[1].morale.saturating_sub(16),
            }
        }
        let opening = self.opportunity();
        if let Some(Opening {
            tactic,
            bonus: Perk::Spirit(points),
            ..
        }) = opening
        {
            for (order, f) in orders.into_iter().zip(&mut self.line) {
                if tactic == order {
                    f.morale = (f.morale + points).min(100);
                }
            }
        }
        let before = self.line.map(Force::alive);
        // Both strikes use the same pre-round state, including in a mutual wipe.
        let mut blows = [self.hit(0, orders, boost), self.hit(1, orders, boost)];
        if special {
            let (side, percent) = match self.officer {
                0 => (1, 145),
                1 => (0, 42),
                2 => (0, 75),
                _ => (1, 115),
            };
            blows[side].0 = ratio(blows[side].0, percent, 100);
        }
        if let Some(event) = opening {
            for (s, order) in orders.into_iter().enumerate() {
                if order != event.tactic {
                    continue;
                }
                let (target, percent) = match event.bonus {
                    Perk::Cover(n) => (s, 100 - n),
                    Perk::Momentum(n) => (1 - s, 100 + n),
                    Perk::Spirit(_) => continue,
                };
                blows[target].0 = ratio(blows[target].0, percent, 100);
            }
        }
        self.focus = (self.focus + 1 + u8::from(orders[0].beats(orders[1]))).min(3);
        let damage = std::array::from_fn(|i| {
            let (n, w, s) = blows[i];
            self.line[i].apply(n, w, s)
        });
        let fallen = std::array::from_fn(|i| difference(before[i], self.line[i].alive()));
        self.rounds.push(Round {
            orders,
            damage,
            fallen,
            after: self.line,
            rallied: boost,
            opening: opening.is_some(),
            special,
            restored,
            focus: self.focus,
        });
        self.next += INTERVAL;
        let [blue, red] = self.line;
        self.outcome = if blue.left() == 0 && red.left() == 0 {
            Some(ResultKind::Draw)
        } else if blue.left() == 0 {
            Some(ResultKind::Loss)
        } else if red.left() == 0 {
            Some(ResultKind::Win)
        } else if blue.fighters() == 0 {
            Some(ResultKind::Loss)
        } else if red.fighters() == 0 {
            Some(ResultKind::Win)
        } else if blue.broken() != red.broken() {
            Some(if blue.broken() {
                ResultKind::Loss
            } else {
                ResultKind::Win
            })
        } else if self.rounds.len() >= MAX_ROUNDS || blue.broken() && red.broken() {
            let score = |f: Force| {
                f.remaining_bp() as u64 * (100 + f.morale as u64) + f.current() as u64 * 240
            };
            let win =
                score(blue) > score(red) || score(blue) == score(red) && self.kind == Kind::Defend;
            Some(if win {
                ResultKind::Win
            } else {
                ResultKind::Loss
            })
        } else {
            None
        };
    }
    /// Explain the same resolution branch used by tick, including a tie at
    /// the round limit. Statistics refer to the final state, never the replay cursor.
    pub fn reason(&self) -> &'static str {
        let [blue, red] = self.line;
        let Some(outcome) = self.outcome else {
            return "交锋尚未结束";
        };
        if outcome == ResultKind::Withdraw {
            return "主动撤出战场";
        }
        if outcome == ResultKind::Draw {
            return "双方同时覆没";
        }
        let lost = if outcome == ResultKind::Win {
            red
        } else {
            blue
        };
        if lost.left() == 0 {
            return if outcome == ResultKind::Win {
                "敌方全部单位生命耗尽"
            } else {
                "我方全部单位生命耗尽"
            };
        }
        if lost.fighters() == 0 {
            return if outcome == ResultKind::Win {
                "敌方仅剩运输车辆"
            } else {
                "我方仅剩运输车辆"
            };
        }
        if blue.broken() && red.broken() {
            return "双方溃退，比较剩余战力与士气";
        }
        if lost.morale <= 15 {
            return if outcome == ResultKind::Win {
                "敌方士气降至 15 或以下"
            } else {
                "我方士气降至 15 或以下"
            };
        }
        if lost.remaining_bp() <= 1500 {
            return if outcome == ResultKind::Win {
                "敌方剩余生命不超过 15%"
            } else {
                "我方剩余生命不超过 15%"
            };
        }
        "第十轮按生命、士气和战力判定"
    }
    pub fn lines_after(&self, n: usize) -> [Force; 2] {
        if n == 0 {
            self.initial()
        } else {
            self.rounds.get(n - 1).map_or(self.line, |r| r.after)
        }
    }
    pub fn simulate(mut self) -> Self {
        for _ in 0..MAX_ROUNDS {
            if self.outcome.is_some() {
                break;
            }
            self.tick();
        }
        self
    }
    pub fn sound_state(&self) -> bool {
        self.site < crate::sea::END
            && self.site != crate::world::COUNT
            && self.focus <= 3
            && (!self.special || self.focus == 3)
            && self.rival < 4
            && self.officer < 4
            && self.rounds.len() <= MAX_ROUNDS
            && (self.outcome.is_some() || self.rounds.len() < MAX_ROUNDS)
            && self.line.iter().all(|f| {
                f.power < 50_000
                    && f.morale <= 100
                    && (0..3).all(|k| f.start[k] < 1000 && f.hp[k] <= HP[k] * f.start[k])
            })
            && self.valid_ledger()
    }
    fn valid_ledger(&self) -> bool {
        let mut before = self.initial();
        for r in &self.rounds {
            if r.focus > 3 || (r.restored != [0; 3] && (!r.special || self.officer != 2)) {
                return false;
            }
            for (s, side) in before.into_iter().enumerate() {
                if r.after[s].start != side.start
                    || r.after[s].power != side.power
                    || r.after[s].morale > 100
                {
                    return false;
                }
                let alive = side.alive();
                for k in 0..3 {
                    let repair = if s == 0 { r.restored[k] } else { 0 };
                    if repair > alive[k] * HP[k] - side.hp[k] {
                        return false;
                    }
                    if (side.hp[k] + repair).checked_sub(r.damage[s][k]) != Some(r.after[s].hp[k]) {
                        return false;
                    }
                }
                if r.fallen[s] != difference(alive, r.after[s].alive()) {
                    return false;
                }
            }
            before = r.after;
        }
        before == self.line
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reserve {
    pub survivors: Crew,
    pub at: u64,
}
pub fn muster(rating: u32, leader: usize) -> Crew {
    let eng = (rating / [52, 27, 40, 45][leader]).max(1);
    let cars = rating / [135, 67, 230, 84][leader];
    let guards = (rating.saturating_sub(eng * 5 + cars * 2) + 5) / 10;
    [guards.max(1), eng, cars]
}
pub fn regroup(crew: Crew, remaining: Option<Reserve>, time: u64) -> Crew {
    let Some(r) = remaining else { return crew };
    let n = (time.saturating_sub(r.at) / 60).min(500) as u32;
    std::array::from_fn(|i| crew[i].min(r.survivors[i].saturating_add(n * [2, 1, 1][i])))
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Front {
    pub live: Vec<Battle>,
    pub history: Vec<std::sync::Arc<Battle>>,
    pub reserves: [Option<Reserve>; crate::world::COUNT],
    pub casualties: Crew,
    pub garrison_lost: Crew,
    pub enemy_lost: Crew,
    pub recovery: [u64; 4],
}
impl Front {
    pub fn get(&self, id: u64) -> Option<&Battle> {
        self.live
            .iter()
            .find(|b| b.id == id)
            .or_else(|| self.history.iter().map(|v| v.as_ref()).find(|b| b.id == id))
    }
    pub fn event(&self, log: u64) -> Option<u64> {
        self.history.iter().find(|b| b.log_id == log).map(|b| b.id)
    }
}
