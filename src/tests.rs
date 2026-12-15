use crate::{game::*, world::*};

fn run(g: &mut Game, i: usize, order: Order) {
    let plan = g.recommend(i, order, 0, None);
    let t = g.quote(plan).round_trip();
    g.dispatch(plan).unwrap();
    g.advance(t, false);
    assert!(g.validate());
}
#[test]
fn cargo_and_crew_are_in_transit_until_return() {
    let mut g = Game::new(false);
    let crew = g.stationed;
    let p = g.recommend(MILL, Order::Gather, 0, None);
    let q = g.quote(p);
    g.dispatch(p).unwrap();
    assert_ne!(g.stationed, crew);
    g.advance(q.travel as u64, false);
    assert_eq!(g.marches[0].leg, Leg::Work);
    g.advance(q.work as u64, false);
    assert_eq!(g.marches[0].leg, Leg::Back);
    g.advance(q.travel as u64 - 1, false);
    let wood = g.stores[1];
    assert_eq!(g.record.delivered, 0);
    assert_ne!(g.stationed, crew);
    g.advance(1, false);
    assert!(g.stores[1] >= wood + q.haul[1]);
    assert_eq!(g.record.delivered, q.haul[1]);
    assert_eq!(g.stationed, crew);
    assert_eq!(g.record.gathered, 1);
}
#[test]
fn duplicate_orders_and_charges_are_atomic() {
    let mut g = Game::new(false);
    let p = g.recommend(MILL, Order::Gather, 0, None);
    g.dispatch(p).unwrap();
    let prev = (g.stores, g.stationed);
    assert!(g.dispatch(p).is_err());
    assert!(
        g.dispatch(Plan {
            officer: p.officer,
            ..g.recommend(2, Order::Claim, 0, None)
        })
        .is_err()
    );
    assert_eq!(prev, (g.stores, g.stationed));
    g.dispatch(g.recommend(2, Order::Gather, 0, None)).unwrap();
    assert_eq!(g.marches.len(), 2);
    assert!(g.dispatch(g.recommend(7, Order::Claim, 0, None)).is_err());
}
#[test]
fn early_recall_returns_only_earned_cargo() {
    for percent in [0, 50, 99] {
        let mut g = Game::new(false);
        let p = g.recommend(MILL, Order::Gather, 1, None);
        let q = g.quote(p);
        let ready = g.stationed;
        g.dispatch(p).unwrap();
        g.advance((q.travel + q.work * percent / 100) as u64, false);
        let id = g.marches[0].id;
        g.recall(id).unwrap();
        assert!(g.recall(id).is_err());
        let expected = q.haul[1] * (q.work * percent / 100) / q.work;
        g.advance(q.travel as u64, false);
        assert_eq!(g.record.delivered, expected);
        assert_eq!(ready, g.stationed);
        assert!(g.marches.is_empty());
    }
    let mut g = Game::new(false);
    let p = g.recommend(5, Order::Raid, 0, None);
    g.dispatch(p).unwrap();
    g.advance(3, false);
    let id = g.marches[0].id;
    g.recall(id).unwrap();
    g.advance(4, false);
    assert!(g.marches.is_empty());
    assert_eq!(g.record.raids, 0);
}
#[test]
fn assault_requires_both_hubs_and_losses_are_counted() {
    let mut g = Game::new(false);
    let p = g.recommend(FORT, Order::Claim, 0, None);
    assert!(g.dispatch(p).is_err());
    run(&mut g, STATION, Order::Claim);
    assert!(!g.owns(STATION));
    assert!(g.record.losses > 0);
    assert_eq!(g.enlisted() + g.record.losses, 29);
}
#[test]
fn occupation_and_survey_have_distinct_effects() {
    let mut g = Game::new(false);
    let def = g.defense(4);
    run(&mut g, 4, Order::Survey);
    assert_eq!(g.defense(4), def * 4 / 5);
    run(&mut g, 4, Order::Raid);
    assert_eq!(g.record.raids, 1);
    assert!(g.defense(4) < def * 4 / 5);
    assert!(g.dispatch(g.recommend(4, Order::Raid, 0, None)).is_err());
    g.advance(421, false);
    assert_eq!(g.defense(4), def);
    let income = g.income();
    run(&mut g, MILL, Order::Claim);
    assert!(g.income()[1] > income[1]);
    g.advance(g.next_attack - g.time, false);
    assert!(g.threat.is_some());
    let mut abandoned = g.clone();
    abandoned.advance(135, false);
    assert!(abandoned.live_at(MILL).is_some());
    abandoned.advance(crate::combat::DURATION as u64, false);
    assert!(!abandoned.owns(MILL));
    run(&mut g, MILL, Order::Guard);
    g.advance(135, false);
    assert!(g.owns(MILL));
    assert_eq!(g.record.defended, 1);
}
#[test]
fn change_of_control_interrupts_field_work() {
    let mut g = Game::new(false);
    run(&mut g, MILL, Order::Claim);
    g.dispatch(g.recommend(MILL, Order::Gather, 2, None))
        .unwrap();
    g.advance(2100, false);
    assert!(!g.owns(MILL));
    assert_eq!(g.record.gathered, 0);
    assert!(g.marches.is_empty());
}
#[test]
fn construction_research_and_training_run_in_parallel() {
    let mut g = Game::new(false);
    g.upgrade(0).unwrap();
    g.upgrade(7).unwrap();
    g.train(0, 5).unwrap();
    let snapshot = g.stores;
    assert!(g.upgrade(2).is_err());
    assert!(g.upgrade(8).is_err());
    assert!(g.train(1, 1).is_err());
    assert_eq!(g.stores, snapshot);
    g.advance(75, false);
    assert_eq!(g.stationed[0], 21);
    assert_eq!(g.levels[7], 1);
    assert_eq!(g.lanes(), 3);
    assert!(g.jobs.iter().all(|j| j.is_none()));
}
#[test]
fn elapsed_time_batching_and_roundtrip_are_equivalent() {
    let mut g = Game::new(false);
    g.upgrade(3).unwrap();
    g.train(0, 5).unwrap();
    g.dispatch(g.recommend(1, Order::Claim, 0, None)).unwrap();
    g.dispatch(g.recommend(2, Order::Gather, 1, None)).unwrap();
    let mut slow = g.clone();
    g.advance(1400, false);
    for _ in 0..1400 {
        slow.advance(1, false);
        assert!(slow.validate());
    }
    assert_eq!(
        serde_json::to_value(&g).unwrap(),
        serde_json::to_value(&slow).unwrap()
    );
    let restored: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    assert!(restored.validate());
}
#[test]
fn offline_never_steals_a_holding_or_double_counts_rewards() {
    let mut g = Game::new(false);
    run(&mut g, 1, Order::Claim);
    g.advance(320, false);
    let countdown = g.threat.unwrap().due - g.time;
    g.advance(28800, true);
    assert_eq!(g.threat.unwrap().due - g.time, countdown);
    assert!(g.owns(1));
    assert_eq!(g.stores, [g.limit(); 4]);
    let events = g.serial;
    g.advance(1800, true);
    assert_eq!(events, g.serial);
    assert!(g.validate());
}
#[test]
fn bounded_storage_does_not_award_unloaded_cargo() {
    let mut g = Game::new(false);
    g.stores[1] = g.limit();
    run(&mut g, 1, Order::Gather);
    assert_eq!(g.stores[1], g.limit());
    assert_eq!(g.record.delivered, 0);
    assert!(g.reports.iter().any(|r| r.line.contains("仓库已满")));
}
#[test]
fn finite_routes_bound_a_convoy_and_end_at_each_site() {
    let g = Game::new(false);
    for site in g.terrain().routes.iter().skip(1) {
        assert_eq!(site.along(0.), g.road(0).at());
        assert!(distance(site.along(1.), site.at()) < 0.01);
        assert!(site.length() > 100.);
        for step in 0..100 {
            assert!(
                distance(
                    site.along(step as f32 / 100.),
                    site.along((step + 1) as f32 / 100.)
                ) <= site.length() / 100. + 0.01
            );
        }
    }
}
#[test]
fn campaign_can_be_won_through_regular_commands() {
    for hard in [false, true] {
        let mut g = Game::new(hard);
        run(&mut g, 1, Order::Gather);
        g.upgrade(0).unwrap();
        g.advance(80, false);
        for i in [6, 11] {
            while g.project_issue(i).is_some() {
                g.advance(45, false);
            }
            g.upgrade(i).unwrap();
            g.advance(90, false);
        }
        for _ in 0..7 {
            for _ in 0..120 {
                if g.train(0, 8).is_ok() {
                    break;
                }
                g.advance(10, false);
            }
            g.advance(70, false);
        }
        assert_eq!(g.record.trained, 56);
        if hard {
            g.advance(2400, false);
            g.train(0, 22).unwrap();
            g.upgrade(7).unwrap();
            g.advance(240, false);
            g.upgrade(11).unwrap();
            g.advance(240, false);
        }
        run(&mut g, FORT, Order::Survey);
        run(&mut g, TOWN, Order::Claim);
        run(&mut g, STATION, Order::Claim);
        run(&mut g, FORT, Order::Claim);
        assert!(
            g.owns(FORT),
            "hard={hard} results={:?}",
            g.front
                .history
                .iter()
                .map(|b| (
                    b.site,
                    b.kind,
                    b.outcome,
                    b.line[0].power,
                    b.line[1].power,
                    b.line.map(|f| f.dead())
                ))
                .collect::<Vec<_>>()
        );
        assert!(g.record.won_at.is_some());
        assert_eq!(g.record.rewards, 127);
        assert!(g.objective().is_none());
        g.advance(900, false);
        assert!(g.threat.is_none());
        assert!(g.validate());
    }
}

#[test]
fn winter_cargo_is_escrowed_until_delivery() {
    let mut g = Game::campaign(true, true);
    run(&mut g, 1, Order::Gather);
    run(&mut g, 11, Order::Claim);
    assert!(g.owns(11));
    let plan = g.recommend(11, Order::Relief, 0, None);
    let q = g.quote(plan);
    let old = g.stores;
    let tiny = Plan {
        crew: [1, 0, 0],
        ..plan
    };
    assert!(g.dispatch(tiny).is_err());
    g.dispatch(plan).unwrap();
    for (i, fee) in q.cost.into_iter().enumerate() {
        assert_eq!(old[i] - fee, g.stores[i]);
    }
    let id = g.marches[0].id;
    g.recall(id).unwrap();
    assert!(!g.rescued);
    let mut expected = g.clone();
    expected.marches.clear();
    expected.advance(1, false);
    g.advance(1, false);
    for (i, v) in RELIEF.iter().enumerate() {
        assert_eq!(g.stores[i], expected.stores[i] + v);
    }
    let before = g.income();
    run(&mut g, 11, Order::Relief);
    assert!(g.rescued);
    assert!(g.income()[0] > before[0]);
    assert!(g.dispatch(plan).is_err());
}
#[test]
fn winter_standard_and_hard_are_winnable() {
    for hard in [false, true] {
        let mut g = Game::campaign(hard, true);
        run(&mut g, 1, Order::Gather);
        run(&mut g, 11, Order::Claim);
        run(&mut g, 11, Order::Relief);
        assert!(g.rescued);
        for i in [0, 6, 7, 11, 11, 11, 7] {
            for _ in 0..150 {
                if g.project_issue(i).is_none() {
                    break;
                }
                g.advance(20, false);
            }
            let time = g.project_time(i);
            g.upgrade(i).unwrap();
            g.advance(time as u64, false);
        }
        for _ in 0..2 {
            for _ in 0..150 {
                if g.can_pay(TRAINING[0].map(|n| n * 39)) {
                    break;
                }
                g.advance(20, false);
            }
            g.train(0, 39).unwrap();
            g.advance(320, false);
        }
        run(&mut g, 4, Order::Raid);
        run(&mut g, 4, Order::Claim);
        if hard {
            run(&mut g, FORT, Order::Survey);
        }
        run(&mut g, 5, Order::Claim);
        assert!(g.fort_open());
        run(&mut g, FORT, Order::Claim);
        assert!(
            g.owns(FORT),
            "hard={hard} results={:?}",
            g.front
                .history
                .iter()
                .map(|b| (
                    b.site,
                    b.kind,
                    b.outcome,
                    b.line[0].power,
                    b.line[1].power,
                    b.line.map(|f| f.dead())
                ))
                .collect::<Vec<_>>()
        );
        assert_eq!(g.record.rewards, 127);
    }
}

#[test]
fn stress_many_commands_and_serialized_continuations() {
    for seed in 0..8u64 {
        let mut g = Game::campaign(seed % 2 == 0, seed % 4 > 1);
        let mut x = seed + 7;
        let mut rand = |n: u64| {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((x >> 32) % n) as usize
        };
        for step in 0..2400 {
            match rand(10) {
                0 => {
                    let _ = g.train(rand(3), rand(11) as u32);
                }
                1 => {
                    let _ = g.upgrade(rand(FACILITIES as u64));
                }
                2 if !g.marches.is_empty() => {
                    let _ = g.recall(g.marches[rand(g.marches.len() as u64)].id);
                }
                _ => {
                    let d = 1 + rand(COUNT as u64 - 1);
                    let o = g.orders(d);
                    let _ = g.dispatch(g.recommend(d, o[rand(o.len() as u64)], rand(3), None));
                }
            }
            g.advance(rand(80) as u64, rand(8) == 0);
            assert!(g.validate(), "seed={seed} step={step}");
            assert_eq!(
                g.enlisted() + g.record.losses,
                (if g.hard { 21 } else { 29 })
                    + g.record.trained
                    + g.jobs[2].map_or(0, |j| j.count)
            );
            if step % 97 == 0 {
                g = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
            }
        }
    }
}

#[test]
fn slots_grow_without_overwriting_campaigns() {
    let mut book = crate::save::Book::default();
    for i in 1..12 {
        book.game.advance(i as u64, false);
        book.switch(i, i % 2 == 0, i % 3 == 1);
    }
    for i in 0..11 {
        book.switch(i, true, true);
        assert_eq!(book.game.time, i as u64 + 1);
        assert_eq!(book.game.winter, i % 3 == 1);
    }
}

#[test]
fn forecast_uses_defense_at_resolution_not_at_dispatch() {
    let mut g = Game::new(false);
    run(&mut g, 4, Order::Survey);
    let expiry = g.places[4].surveyed_to;
    g.advance(expiry - g.time - 20, false);
    let p = g.recommend(4, Order::Claim, 0, None);
    assert_eq!(g.defense(4), 184);
    assert_eq!(g.quote(p).defense, 230);
}
#[test]
fn raids_weaken_incoming_counterattack() {
    let mut g = Game::new(false);
    g.train(0, 15).unwrap();
    g.advance(120, false);
    run(&mut g, 1, Order::Claim);
    g.advance(g.next_attack - g.time, false);
    let start = g.threat.unwrap().power;
    let raid = g.recommend(4, Order::Raid, 0, None);
    let q = g.quote(raid);
    g.dispatch(raid).unwrap();
    g.advance((q.travel + q.work) as u64, false);
    assert_eq!(g.threat.unwrap().power, start - 25);
    g.advance(135, false);
    assert_eq!(g.record.defended, 1);
}

#[test]
fn worlds_are_connected_replayable_and_varied() {
    use crate::terrain::*;
    let mut maps = std::collections::HashSet::new();
    for n in 0..40u32 {
        let seed = n.wrapping_mul(0x9e37_79b9);
        let g = Game::with_seed(n % 2 == 0, n % 3 == 0, seed);
        let map = g.terrain();
        assert!(maps.insert(map.spots));
        for (i, road) in map.routes.iter().enumerate().skip(1) {
            assert!(map.tile(map.spots[i]).altitude > 0.);
            assert_eq!(road.nodes.first().copied(), Some(center(CAMP[0])));
            assert_eq!(road.at(), center(map.spots[i]));
            assert!(road.nodes.iter().all(|&pos| map.tile(cell(pos)).passable()));
            for pair in road.nodes.windows(2) {
                assert!(distance(pair[0], pair[1]) < CELL * 1.415);
            }
        }
        if n % 8 == 0 {
            let restored: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
            assert_eq!(map.spots, restored.terrain().spots);
            for (i, route) in map.routes.iter().enumerate().skip(1) {
                assert_eq!(route.nodes, restored.road(i).nodes);
            }
        }
    }
}
#[test]
fn relocation_keeps_the_upgrade_and_excludes_invalid_cells() {
    use crate::terrain::CAMP;
    let mut g = Game::new(false);
    g.upgrade(2).unwrap();
    assert!(g.relocate(0, (52, 89)).is_err());
    assert!(g.relocate(2, CAMP[1]).is_err());
    assert!(g.relocate(2, (0, 0)).is_err());
    let next = (50, 81);
    g.relocate(2, next).unwrap();
    g.advance(60, false);
    assert_eq!(g.levels[2], 2);
    let restored: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    assert_eq!(restored.camp[2], next);
    assert_eq!(restored.income(), g.income());
}
#[test]
fn legacy_save_has_the_original_twelve_owners() {
    let mut g = Game::new(false);
    run(&mut g, MILL, Order::Claim);
    let mut data = serde_json::to_value(&g).unwrap();
    let obj = data.as_object_mut().unwrap();
    obj.remove("camp");
    obj.remove("seed");
    obj.get_mut("places")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .truncate(12);
    let upgraded: Game = serde_json::from_value(data).unwrap();
    assert!(upgraded.owns(MILL));
    assert_eq!(upgraded.control(), 1);
    assert!(upgraded.validate());
}
#[test]
fn first_claim_while_closed_preserves_the_grace_period() {
    let mut g = Game::new(false);
    let p = g.recommend(MILL, Order::Claim, 0, None);
    g.dispatch(p).unwrap();
    g.advance(143, true);
    assert!(g.owns(MILL));
    assert_eq!(g.next_attack - g.time, 240);
}

#[test]
fn wipe_removes_march_and_never_awards_loot() {
    use crate::combat::*;
    let mut g = Game::new(false);
    let original = g.stationed;
    let p = Plan {
        crew: [1, 0, 0],
        ..g.recommend(STATION, Order::Raid, 0, None)
    };
    let q = g.quote(p);
    g.dispatch(p).unwrap();
    g.advance(q.round_trip(), false);
    let report = &g.front.history[0];
    assert_eq!(report.line[0].alive(), [0; 3]);
    assert_eq!(report.outcome, Some(ResultKind::Loss));
    assert_eq!(g.front.casualties, [1, 0, 0]);
    assert_eq!(g.stationed[0] + 1, original[0]);
    assert!(g.marches.is_empty());
    assert_eq!(g.record.delivered, 0);
    assert_eq!(g.record.raids, 0);
    assert_eq!(report.cargo, [0; 4]);
    assert_eq!(g.experience[p.officer], 0);
    assert_eq!(
        g.reports
            .iter()
            .filter(|r| r.title.contains("回港"))
            .count(),
        0
    );
    g.advance(7200, false);
    assert_eq!(g.stationed[0], original[0] - 1);
}
#[test]
fn retreat_preserves_only_survivors_and_cannot_settle_twice() {
    use crate::combat::*;
    let mut g = Game::new(false);
    let p = g.recommend(4, Order::Raid, 0, None);
    let q = g.quote(p);
    let ready = g.stationed;
    g.dispatch(p).unwrap();
    g.advance(q.travel as u64 + INTERVAL * 2, false);
    let b = &g.front.live[0];
    let id = b.id;
    let lost = b.line[0].dead();
    assert!(headcount(lost) > 0);
    g.withdraw(id).unwrap();
    assert!(g.withdraw(id).is_err() && g.recall(id).is_err());
    g.advance(q.travel as u64, false);
    assert_eq!(g.stationed, difference(ready, lost));
    assert_eq!(g.record.losses, headcount(lost));
    assert_eq!(g.record.raids, 0);
    assert_eq!(g.record.delivered, 0);
    assert_eq!(g.front.history[0].outcome, Some(ResultKind::Withdraw));
}
#[test]
fn manual_commands_and_reload_resume_same_round() {
    use crate::combat::*;
    let mut g = Game::new(false);
    run(&mut g, 4, Order::Survey);
    let p = g.recommend(4, Order::Raid, 0, None);
    let q = g.quote(p);
    g.dispatch(p).unwrap();
    g.advance(q.travel as u64, false);
    let id = g.front.live[0].id;
    g.advance(2, false);
    g.rally(id).unwrap();
    assert!(g.rally(id).is_err());
    let counter = g.front.live[0].intent().counter();
    g.change_order(id, Some(counter)).unwrap();
    let mut copy: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    assert!(copy.validate());
    g.advance(333, false);
    for _ in 0..333 {
        copy.advance(1, false);
    }
    assert_eq!(g.front.history, copy.front.history);
    assert_eq!(g.stationed, copy.stationed);
    assert_eq!(g.stores, copy.stores);
    let battle = &g.front.history[0];
    assert!(battle.rounds[1].rallied);
    assert_eq!(battle.rounds[1].orders[0], counter);
    assert_eq!(battle.rounds.iter().filter(|r| r.rallied).count(), 1);
    assert_eq!(battle.outcome, Some(ResultKind::Win));
    assert_eq!(g.record.delivered, headcount_cargo(battle.cargo));
}
fn headcount_cargo(c: Cargo) -> u32 {
    c.iter().sum()
}
#[test]
fn battle_math_preserves_hp_death_counts_and_replay() {
    use crate::combat::*;
    for k in 1..=4096u32 {
        let c = [k % 141, (k * 7) % 45, k % 21];
        let d = 1 + (k * 39) % 1100;
        let p = strength(c);
        let b = Battle::new(
            1,
            5,
            Kind::Claim,
            0,
            k as usize % 4,
            k,
            [Force::new(c, p), Force::new(muster(d, k as usize % 4), d)],
        );
        let sim = b.clone().simulate();
        assert_eq!(sim, b.simulate());
        assert!(sim.rounds.len() <= MAX_ROUNDS && sim.outcome.is_some());
        let mut before = sim.initial();
        for r in &sim.rounds {
            for (i, f) in before.iter().enumerate() {
                for (j, max) in HP.iter().enumerate() {
                    assert_eq!(f.hp[j], r.after[i].hp[j] + r.damage[i][j]);
                    assert_eq!(f.alive()[j], r.after[i].alive()[j] + r.fallen[i][j]);
                    assert_eq!(r.after[i].alive()[j], r.after[i].hp[j].div_ceil(*max));
                }
                assert!(r.after[i].morale <= 100);
            }
            before = r.after;
        }
        assert_eq!(before, sim.line);
    }
}
#[test]
fn winning_a_raid_cannot_ship_more_than_surviving_capacity() {
    let mut g = Game::new(false);
    run(&mut g, 4, Order::Survey);
    let p = g.recommend(4, Order::Raid, 0, None);
    let forecast = g.forecast(p);
    run(&mut g, 4, Order::Raid);
    let actual = &g.front.history[0];
    assert_eq!(actual.rounds, forecast.rounds);
    let left = Plan {
        crew: actual.line[0].alive(),
        ..p
    };
    assert!(headcount_cargo(actual.cargo) <= g.quote(left).load);
    assert_eq!(g.record.raids, 1);
    assert!(g.front.reserves[4].is_some());
}

#[test]
fn each_side_can_counter_and_the_same_match_can_end_differently() {
    use crate::combat::*;
    for &stance in &Move::ALL {
        assert!(stance.counter().beats(stance));
        assert!(!stance.beats(stance.counter()));
    }
    let force = Force::new([15, 5, 3], 181);
    let mut stronger = Battle::new(7, 1, Kind::Claim, 0, 0, 1, [force, force]);
    let mut weaker = stronger.clone();
    for _ in 0..MAX_ROUNDS {
        stronger.choice = Some(stronger.intent().counter());
        stronger.tick();
        weaker.choice = Some(weaker.intent().counter().counter());
        weaker.tick();
    }
    assert_eq!(stronger.outcome, Some(ResultKind::Win));
    assert_eq!(weaker.outcome, Some(ResultKind::Loss));
    assert!(stronger.line[0].left() > weaker.line[0].left());
}
#[test]
fn trucks_alone_cannot_claim_a_site() {
    let mut g = Game::new(false);
    let p = Plan {
        crew: [0, 0, 1],
        ..g.recommend(1, Order::Claim, 0, None)
    };
    let old = g.stores;
    assert!(g.dispatch(p).is_err());
    assert_eq!(old, g.stores);
    assert!(g.marches.is_empty());
}
#[test]
fn two_concurrent_battles_preserve_units_and_single_return() {
    let mut g = Game::new(false);
    let size = g.enlisted();
    for site in [1, 2] {
        let p = Plan {
            crew: [7, 3, 1],
            ..g.recommend(site, Order::Claim, 0, None)
        };
        g.dispatch(p).unwrap();
    }
    let mut copy = g.clone();
    for _ in 0..140 {
        g.advance(1, false);
        assert_eq!(g.enlisted() + g.record.losses, size);
        assert!(g.validate());
    }
    copy.advance(140, false);
    assert_eq!(copy.front.history, g.front.history);
    assert_eq!(g.front.history.len(), 2);
    assert_eq!(copy.stationed, g.stationed);
    assert!(g.marches.is_empty());
    assert!(g.front.live.is_empty());
}
#[test]
fn defending_force_is_separate_and_pauses_offline() {
    let mut g = Game::new(false);
    run(&mut g, 1, Order::Claim);
    g.advance(g.next_attack - g.time, false);
    let t = g.threat.unwrap();
    assert!(g.places[t.source].side == Side::Red);
    let path = g.terrain().between(t.source, t.site);
    assert_eq!(path.at(), g.road(t.site).at());
    g.advance(t.due - g.time + 2, false);
    let round = g.live_at(t.site).unwrap().rounds.clone();
    g.advance(28800, true);
    assert_eq!(round, g.live_at(t.site).unwrap().rounds);
    let old = g.stationed;
    g.advance(40, false);
    assert_eq!(g.stationed, old);
    assert!(g.front.garrison_lost.iter().sum::<u32>() > 0);
}
#[test]
fn report_inspection_does_not_change_the_campaign() {
    let mut g = Game::new(false);
    run(&mut g, 12, Order::Raid);
    let before = serde_json::to_vec(&g).unwrap();
    let b = &g.front.history[0];
    for _ in 0..50 {
        let id = g.front.event(b.log_id).unwrap();
        let record = g.front.get(id).unwrap();
        assert_eq!(record.rounds.last().unwrap().after, record.line);
    }
    assert_eq!(before, serde_json::to_vec(&g).unwrap());
}
