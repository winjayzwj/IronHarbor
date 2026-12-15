//! Six self-contained command exercises. A drill owns only a Battle and its local
//! playhead. It cannot debit a campaign, trigger a return trip or award cargo.
use crate::{combat::*, sea::sea_id, world::*};

#[derive(Debug, Clone, Copy)]
pub enum Goal {
    Before(usize),
    Keep(u32),
    Morale(u32),
    Counters(usize),
    NoRally,
    NoCarsLost,
    Specials(usize),
}
impl Goal {
    pub fn description(self) -> String {
        match self {
            Self::Before(n) => format!("{n} 回合内取胜"),
            Self::Keep(n) => format!("保留至少 {n}% 生命"),
            Self::Morale(n) => format!("士气不低于 {n}"),
            Self::Counters(n) => format!("成功克制 {n} 次"),
            Self::NoRally => "全程不用鼓舞".into(),
            Self::NoCarsLost => "所有车辆幸存".into(),
            Self::Specials(n) => format!("发动 {n} 次特技"),
        }
    }
    pub fn progress(self, b: &Battle) -> (String, bool) {
        let label = match self {
            Self::Before(n) => format!("限时  {} / {n} 轮", b.rounds.len()),
            Self::Keep(n) => format!("生命  {}% / {n}%", b.line[0].remaining_bp() / 100),
            Self::Morale(n) => format!("士气  {} / {n}", b.line[0].morale),
            Self::Counters(n) => format!(
                "克制  {} / {n}",
                b.rounds
                    .iter()
                    .filter(|r| r.orders[0].beats(r.orders[1]))
                    .count()
            ),
            Self::NoRally => if b.rallied {
                "已鼓舞"
            } else {
                "不用鼓舞"
            }
            .into(),
            Self::NoCarsLost => format!("车辆  {} / {}", b.line[0].alive()[2], b.line[0].start[2]),
            Self::Specials(n) => format!(
                "特技  {} / {n}",
                b.rounds.iter().filter(|r| r.special).count()
            ),
        };
        (label, self.reached(b))
    }
    fn reached(self, b: &Battle) -> bool {
        match self {
            Self::Before(n) => b.rounds.len() <= n,
            Self::Keep(n) => b.line[0].remaining_bp() >= n * 100,
            Self::Morale(n) => b.line[0].morale >= n,
            Self::Counters(n) => {
                b.rounds
                    .iter()
                    .filter(|r| r.orders[0].beats(r.orders[1]))
                    .count()
                    >= n
            }
            Self::NoRally => !b.rallied,
            Self::NoCarsLost => b.line[0].dead()[2] == 0,
            Self::Specials(n) => b.rounds.iter().filter(|r| r.special).count() >= n,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Lesson {
    pub title: &'static str,
    pub site: usize,
    pub field: Field,
    pub rival: usize,
    pub crew: Crew,
    pub power: [u32; 2],
    pub goals: [Goal; 2],
}
use Field::*;
use Goal::*;
pub const COURSES: [Lesson; 6] = [
    Lesson {
        title: "初抵山谷",
        site: MILL,
        field: Valley,
        rival: 0,
        crew: [9, 3, 1],
        power: [120, 105],
        goals: [Counters(2), Keep(70)],
    },
    Lesson {
        title: "雾港护送",
        site: sea_id(5),
        field: Port,
        rival: 1,
        crew: [8, 4, 4],
        power: [121, 123],
        goals: [NoCarsLost, Specials(1)],
    },
    Lesson {
        title: "北境破冰",
        site: sea_id(3),
        field: Snow,
        rival: 2,
        crew: [15, 4, 2],
        power: [178, 200],
        goals: [Morale(65), Before(8)],
    },
    Lesson {
        title: "沙海来客",
        site: sea_id(8),
        field: Dunes,
        rival: 1,
        crew: [18, 5, 3],
        power: [224, 270],
        goals: [Counters(5), NoRally],
    },
    Lesson {
        title: "潮汐之巅",
        site: sea_id(10),
        field: Jungle,
        rival: 3,
        crew: [21, 6, 4],
        power: [263, 342],
        goals: [Specials(2), Keep(62)],
    },
    Lesson {
        title: "末班列车",
        site: STATION,
        field: Rail,
        rival: 0,
        crew: [26, 8, 4],
        power: [320, 460],
        goals: [Before(9), Morale(58)],
    },
];

#[derive(Clone)]
pub struct Drill {
    pub index: usize,
    pub battle: Battle,
    pub seconds: f64,
    pub paused: bool,
    pub stop_after_round: bool,
}
impl Drill {
    pub fn start(index: usize, officer: usize, step: bool) -> Self {
        let lesson = COURSES[index];
        let [blue, red] = lesson.power;
        let mut battle = Battle::new(
            0,
            lesson.site,
            Kind::Claim,
            officer,
            lesson.rival,
            0x51ec3 + index as u32 * 371,
            [
                Force::new(lesson.crew, blue),
                Force::new(muster(red, lesson.rival), red),
            ],
        );
        battle.field = lesson.field;
        Self {
            index,
            battle,
            seconds: 0.,
            paused: step,
            stop_after_round: step,
        }
    }
    pub fn step(&mut self) {
        self.paused = false;
        self.stop_after_round = true;
    }
    pub fn toggle(&mut self) {
        self.paused = !self.paused;
        self.stop_after_round = false;
    }
    pub fn advance(&mut self, dt: f64) -> bool {
        if self.paused || self.battle.outcome.is_some() {
            return false;
        }
        self.seconds += dt.max(0.);
        let mut changed = false;
        while self.seconds >= self.battle.next as f64 {
            self.battle.tick();
            changed = true;
            if self.battle.outcome.is_some() || self.stop_after_round {
                self.seconds = (self.battle.next - INTERVAL) as f64;
                self.paused = true;
                break;
            }
        }
        changed
    }
    pub fn stars(&self) -> u8 {
        if self.battle.outcome != Some(ResultKind::Win) {
            return 0;
        }
        1 + COURSES[self.index]
            .goals
            .iter()
            .filter(|goal| goal.reached(&self.battle))
            .count() as u8
    }
    pub fn summary(&self) -> String {
        let [a, b] = COURSES[self.index].goals;
        let result = |g: Goal| {
            if self.stars() > 0 && g.reached(&self.battle) {
                "✓"
            } else {
                "·"
            }
        };
        format!(
            "{} {}      {} {}",
            result(a),
            a.description(),
            result(b),
            b.description()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn practice_respects_pause_and_never_skips_a_round() {
        let mut d = Drill::start(0, 1, true);
        assert!(!d.advance(18.));
        d.step();
        assert!(!d.advance(1.8));
        assert!(d.advance(12.));
        assert_eq!(d.battle.rounds.len(), 1);
        assert_eq!(d.seconds, 2.);
        assert!(d.paused);
        d.toggle();
        d.advance(127.);
        let result = d.battle.clone();
        assert!(result.outcome.is_some());
        d.step();
        assert!(!d.advance(900.));
        assert_eq!(result, d.battle);
        assert_eq!(d.battle, Drill::start(0, 1, false).battle.simulate());
    }

    #[test]
    fn each_challenge_has_a_three_star_solution() {
        for (index, lesson) in COURSES.iter().enumerate() {
            let mut best = 0;
            let mut auto = Vec::new();
            let mut all = Vec::new();
            for officer in 0..4 {
                let mut d = Drill::start(index, officer, false);
                d.advance(60.);
                auto.push(d.stars());
                let mut runs = 0;
                for rally in 0..=10 {
                    let mut d = Drill::start(index, officer, true);
                    while d.battle.outcome.is_none() {
                        let b = &mut d.battle;
                        b.choice = Some(b.intent().counter());
                        if b.focus == 3 {
                            b.queue_signal().unwrap();
                        }
                        if b.rounds.len() == rally {
                            b.queue_rally().unwrap();
                        }
                        d.step();
                        assert!(d.advance(2.));
                    }
                    runs = runs.max(d.stars());
                }
                best = best.max(runs);
                all.push(runs);
            }
            eprintln!("{} auto={auto:?} command={all:?}", lesson.title);
            assert_eq!(best, 3, "{}", lesson.title);
        }
    }
}
