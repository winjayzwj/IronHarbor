//! State transitions between a field march, a battle and a return trip.
//! Losses are booked once per round, never on playback or a second time at port.
use crate::sea::{PORTS, overseas, place_name};
use crate::{combat::*, game::*, world::*};
use std::sync::Arc;

impl Game {
    pub fn enemy_leader(&self, site: usize) -> usize {
        if overseas(site) {
            return PORTS[site - COUNT].rival;
        }
        if site == FORT {
            0
        } else if self.places[site].side == Side::Free {
            2
        } else {
            match site {
                4 | 5 | 27 => 1,
                10 | 20 | 30 => 3,
                _ => (site + self.seed as usize) % 4,
            }
        }
    }
    pub fn site_force(&self, i: usize, at: u64) -> Force {
        if overseas(i) {
            return self.sea_force(i - COUNT, at);
        }
        let p = self.places[i];
        let rating = self.base_rating(i);
        let full = muster(rating, self.enemy_leader(i));
        let crew = regroup(full, self.front.reserves[i], at);
        let mut power = rating * strength(crew) / strength(full).max(1);
        if p.side != Side::Blue {
            if p.surveyed_to > at {
                power = power * 4 / 5;
            }
            if p.depleted_to > at {
                power = power * 3 / 4;
            }
        }
        Force::new(crew, power)
    }
    fn encounter(&self, p: Plan, q: Quote, id: u64, arrival: u64) -> Battle {
        let i = p.dest;
        let kind = if p.order == Order::Raid {
            Kind::Raid
        } else {
            Kind::Claim
        };
        let enemy = self.site_force(i, arrival);
        let seed = self.seed.rotate_left(11)
            ^ (i as u32 * 1351)
            ^ self.record.captures
            ^ self.record.raids.rotate_left(5);
        let mut battle = Battle::new(
            id,
            i,
            kind,
            p.officer,
            self.enemy_leader(i),
            seed,
            [Force::new(p.crew, q.power), enemy],
        );
        battle.field = Field::place(i, self.winter);
        battle.focus = self.ocean.fittings[2] as u8;
        battle.begin(arrival);
        battle
    }
    pub fn forecast(&self, p: Plan) -> Battle {
        let q = self.quote(p);
        self.encounter(p, q, 0, self.time + q.travel as u64)
            .simulate()
    }
    pub(crate) fn begin_encounter(&mut self, m: &mut March) {
        m.from = self.time;
        m.until = self.time + DURATION as u64;
        let b = self.encounter(m.plan, m.quote, m.id, self.time);
        self.report(
            Channel::Dispatch,
            b.site,
            format!("{} · 交锋开始", place_name(b.site)),
            format!(
                "{} 对阵 {} · {}",
                OFFICERS[b.officer], FLAGS[b.rival], ADVERSARIES[b.rival]
            ),
        );
        self.front.live.push(b);
    }
    pub(crate) fn begin_defense(&mut self, t: Threat) {
        let i = t.site;
        let enemy = (self.wave as usize + 1) % 4;
        let red = Force::new(muster(t.power, enemy), t.power);
        self.report(
            Channel::Warning,
            i,
            format!("{} · 守卫战", SITES[i].name),
            format!("{}已抵达，地方守备队迎战", ADVERSARIES[enemy]),
        );
        let mut b = Battle::new(
            self.serial,
            i,
            Kind::Defend,
            0,
            enemy,
            self.seed ^ self.wave,
            [self.site_force(i, self.time), red],
        );
        b.field = Field::place(i, self.winter);
        b.focus = self.ocean.fittings[2] as u8;
        b.begin(self.time);
        self.front.live.push(b);
    }
    pub fn live_at(&self, i: usize) -> Option<&Battle> {
        self.front.live.iter().find(|b| b.site == i)
    }
    pub fn change_order(&mut self, id: u64, choice: Option<Move>) -> Result<(), String> {
        let b = self
            .front
            .live
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or("交锋已结束")?;
        b.choice = choice;
        Ok(())
    }
    pub fn signal(&mut self, id: u64) -> Result<(), String> {
        let b = self
            .front
            .live
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or("战斗已结束")?;
        b.queue_signal()
    }
    pub fn rally(&mut self, id: u64) -> Result<(), String> {
        let b = self
            .front
            .live
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or("交锋已结束")?;
        b.queue_rally()
    }
    pub fn withdraw(&mut self, id: u64) -> Result<(), String> {
        let index = self
            .front
            .live
            .iter()
            .position(|b| b.id == id)
            .ok_or("交锋已结束")?;
        let mut b = self.front.live.remove(index);
        b.outcome = Some(ResultKind::Withdraw);
        self.settle(b);
        Ok(())
    }
    pub(crate) fn advance_battles(&mut self) {
        for i in (0..self.front.live.len()).rev() {
            if self.front.live[i].next > self.time {
                continue;
            }
            let b = &mut self.front.live[i];
            b.tick();
            let last = b.rounds.last().unwrap();
            let field = b.kind != Kind::Defend;
            if field {
                let m = self
                    .marches
                    .iter_mut()
                    .find(|m| m.id == b.id)
                    .expect("live expedition");
                m.plan.crew = b.line[0].alive();
                self.record.losses += headcount(last.fallen[0]);
            }
            for k in 0..3 {
                self.front.enemy_lost[k] += last.fallen[1][k];
                if field {
                    self.front.casualties[k] += last.fallen[0][k];
                } else {
                    self.front.garrison_lost[k] += last.fallen[0][k];
                }
            }
            if b.outcome.is_some() {
                let resolved = self.front.live.remove(i);
                self.settle(resolved);
            }
        }
    }
    fn settle(&mut self, mut b: Battle) {
        let win = b.outcome == Some(ResultKind::Win);
        let i = b.site;
        let [us, them] = b.line;
        let mut title = b.outcome.unwrap().name();
        let back = us.alive();
        if b.kind == Kind::Defend {
            if win {
                self.front.reserves[i] = Some(Reserve {
                    survivors: back,
                    at: self.time,
                });
                self.record.defended += 1;
                title = "守卫成功";
            } else {
                self.places[i] = Holding {
                    side: Side::Red,
                    guard: 0,
                    surveyed_to: 0,
                    depleted_to: 0,
                };
                self.front.reserves[i] = Some(Reserve {
                    survivors: them.alive(),
                    at: self.time,
                });
                title = "据点失守";
            }
        } else {
            let reserve = Some(Reserve {
                survivors: them.alive(),
                at: self.time,
            });
            if overseas(i) {
                self.ocean.ports[i - COUNT].reserve = reserve;
            } else {
                self.front.reserves[i] = reserve;
            }
            let index = self
                .marches
                .iter()
                .position(|m| m.id == b.id)
                .expect("battle and march are linked");
            let mut m = self.marches.remove(index);
            if headcount(back) > 0 {
                if win {
                    self.finish_action(&mut m);
                    if m.completed {
                        if overseas(i) {
                            title = "夺港成功";
                        } else if b.kind == Kind::Claim {
                            self.front.reserves[i] = None;
                            title = "占领成功";
                        } else {
                            title = "掠夺成功";
                        }
                        b.cargo = m.carried;
                    } else {
                        title = "胜出 · 通路中断";
                    }
                }
                m.leg = Leg::Back;
                m.from = self.time;
                m.until = self.time + m.quote.travel as u64;
                self.marches.push(m);
            } else {
                self.front.recovery[b.officer] = self.time + 90;
                title = "全队覆没";
            }
        }
        let [a, c, v] = us.dead();
        let [ea, ec, ev] = them.dead();
        self.report(
            if win {
                Channel::Battle
            } else {
                Channel::Warning
            },
            i,
            format!("{} · {title}", place_name(i)),
            format!(
                "我方阵亡 {}   车辆损毁 {}    /    敌方阵亡 {}   车辆损毁 {}    ·    {} 回合",
                a + c,
                v,
                ea + ec,
                ev,
                b.rounds.len()
            ),
        );
        b.log_id = self.serial;
        self.front.history.insert(0, Arc::new(b));
        self.front.history.truncate(20);
    }

    pub fn validate_battles(&self) -> bool {
        let f = &self.front;
        if f.live.len() > 5
            || f.history.len() > 20
            || f.reserves
                .iter()
                .flatten()
                .any(|r| r.at > self.time || r.survivors.iter().any(|&v| v >= 1000))
        {
            return false;
        }
        for (i, b) in f.live.iter().enumerate() {
            if !b.sound_state()
                || b.outcome.is_some()
                || b.next <= self.time
                || b.next > self.time + INTERVAL
                || b.start > self.time
                || f.live[..i]
                    .iter()
                    .any(|other| other.id == b.id || other.site == b.site)
            {
                return false;
            }
            if b.kind == Kind::Defend {
                if overseas(b.site) || !self.owns(b.site) {
                    return false;
                }
            } else if !self.marches.iter().any(|m| {
                m.id == b.id
                    && m.plan.dest == b.site
                    && m.plan.crew == b.line[0].alive()
                    && m.leg == Leg::Work
                    && m.until == b.start + DURATION as u64
            }) {
                return false;
            }
        }
        f.history
            .iter()
            .all(|b| b.sound_state() && b.outcome.is_some())
    }
}
