use crate::{field::*, game::*, world::*};
fn fresh(seed: u32) -> Game {
    let mut g = Game::with_seed(false, false, seed);
    g.enter_field();
    g
}
fn blue(g: &Game) -> Vec<u32> {
    g.field
        .as_ref()
        .unwrap()
        .units
        .iter()
        .filter(|u| !u.red)
        .map(|u| u.id)
        .collect()
}
fn isolated() -> Game {
    let mut g = fresh(731097);
    g.field.as_mut().unwrap().next_wave = 100_000;
    g
}
#[test]
fn empty_home_faces_real_siege() {
    let mut g = fresh(731097);
    let ids = blue(&g);
    g.command(&ids, Duty::Move((71, 114))).unwrap();
    let mut hits = 0;
    for sec in 1..=181 {
        g.advance(1, false);
        let w = g.field.as_ref().unwrap();
        if sec % 10 == 0 || w.defeated {
            eprintln!(
                "{sec}s wave={} red={} stationary={:?} farm={:?} gate={} lost={} red_credit={} loot={} ai={:?}",
                w.wave,
                w.red_count(),
                g.stationed,
                g.places[1].side,
                w.gate(&g),
                g.record.losses,
                w.stats.income,
                w.stats.taken,
                w.threat().map(|v| (grid(v.pos), v.duty))
            );
        }
        if w.hq_damage > 0 {
            hits += 1;
        }
        assert!(g.validate(), "bad state at {sec}");
        if w.defeated {
            break;
        }
    }
    let w = g.field.as_ref().unwrap();
    assert!(hits > 0);
    assert_eq!(g.places[MILL].side, Side::Red);
    assert!(w.stats.income > 0);
    assert!(w.defeated);
    assert!(g.regroup_harbor().is_ok());
    assert!(g.regroup_harbor().is_err());
    assert!(g.validate());
}

#[test]
fn single_select_move_hold_and_recall_across_the_river() {
    let mut g = isolated();
    let ids = blue(&g);
    let n = g.enlisted();
    let dest = (138, 93);
    let count = g.command(&ids[..12], Duty::Move(dest)).unwrap();
    assert_eq!(count, 12);
    assert_eq!(g.stationed, [4, 8, 5]);
    assert_eq!(g.enlisted(), n);
    let mut crossed = false;
    for _ in 0..720 {
        g.field_ticks(1);
        for u in g.field.as_ref().unwrap().units.iter().take(count) {
            let c = grid(u.pos);
            assert!(g.terrain().tile(c).passable());
            crossed |= g.terrain().tile(c).bridge;
        }
    }
    let w = g.field.as_ref().unwrap();
    for u in &w.units[..count] {
        assert!(
            d2(at(dest), u.pos) < 120 * 120,
            "{:?} {:?} {:?}",
            grid(u.pos),
            u.duty,
            u.slot
        );
    }
    assert!(crossed);
    g.command(&ids[..count], Duty::Home).unwrap();
    g.advance(75, false);
    assert_eq!(g.stationed, [16, 8, 5]);
    assert_eq!(g.enlisted(), n);
    assert!(g.validate());
}

#[test]
fn field_claim_takes_a_real_site() {
    let mut g = isolated();
    let before = g.enlisted();
    let p = g.recommend(12, Order::Claim, 0, None);
    g.dispatch(p).unwrap();
    assert!(g.marches.is_empty());
    assert!(!g.free(p.officer));
    g.advance(48, false);
    let w = g.field.as_ref().unwrap();
    eprintln!(
        "deployed={} lost={:?} post={:?} states={:?}",
        w.deployed(),
        w.stats.lost,
        w.posts[12],
        w.units
            .iter()
            .filter(|u| u.captain.is_some())
            .map(|u| (grid(u.pos), u.duty))
            .collect::<Vec<_>>()
    );
    assert!(g.owns(12));
    assert!(g.front.live.is_empty());
    assert_eq!(before, g.enlisted() + g.record.losses);
    assert!(g.validate());
    g.command(&blue(&g), Duty::Home).unwrap();
    g.advance(55, false);
    assert!(g.free(p.officer));
    assert_eq!(g.field.as_ref().unwrap().deployed(), 0);
    assert!(g.validate());
}

#[test]
fn defended_harbor_has_a_first_response_window() {
    let mut breaches = 0;
    let mut red_income = 0;
    let mut lost = 0;
    let mut idle = 0;
    for seed in 0..16 {
        let mut g = fresh(seed);
        let n = g.enlisted();
        for _ in 0..12 {
            g.advance(10, false);
            assert_eq!(n, g.enlisted() + g.record.losses);
            assert!(g.validate());
        }
        let w = g.field.as_ref().unwrap();
        breaches += u32::from(w.defeated);
        red_income += w.stats.income;
        lost += g.record.losses;
        idle += w.red_count();
    }
    eprintln!(
        "first two minutes of unattended play cases=16 breaches={breaches}, total AI income={red_income}, losses={lost}, red present={idle}"
    );
    assert!(breaches < 4);
}
#[test]
fn orders_are_deterministic_through_reload() {
    let mut g = fresh(731097);
    let ids = blue(&g);
    g.make_group(&ids[..12], 1).unwrap();
    g.command(&ids[..12], Duty::Take(MILL)).unwrap();
    g.advance(14, false);
    g.field_ticks(7);
    let mut loaded: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    assert!(loaded.validate());
    g.advance(70, false);
    for _ in 0..700 {
        loaded.field_ticks(1);
    }
    assert_eq!(
        serde_json::to_string(&loaded).unwrap(),
        serde_json::to_string(&g).unwrap()
    );
    let held = g.field.as_ref().unwrap();
    eprintln!(
        "MILL {:?} red={} lost={:?} defeated={} base={} flags={}",
        g.places[MILL].side,
        held.red_count(),
        held.stats.lost,
        held.defeated,
        held.gate(&g),
        held.stats.flags
    );
}
#[test]
fn offline_freezes_base_and_enemies() {
    let mut g = fresh(851);
    g.advance(12, false);
    let w = g.field.as_ref().unwrap();
    assert!(w.red_count() > 0);
    let before = serde_json::to_vec(w).unwrap();
    g.advance(28800, true);
    assert_eq!(
        before,
        serde_json::to_vec(&g.field.as_ref().unwrap()).unwrap()
    );
    assert!(g.validate());
}
#[test]
fn raid_returns_every_survivor_under_guard() {
    let mut g = isolated();
    let ids = blue(&g);
    g.command(&ids, Duty::Raid(12)).unwrap();
    let before = g.record.delivered;
    for _ in 0..10 {
        g.advance(6, false);
        assert!(g.validate());
    }
    assert_eq!(g.record.raids, 1);
    assert!(g.record.delivered > before);
    let w = g.field.as_ref().unwrap();
    assert_eq!(
        w.deployed(),
        0,
        "{:?}",
        w.units.iter().filter(|u| !u.at_base()).collect::<Vec<_>>()
    );
    assert!(!g.owns(12));
    assert!(g.command(&ids, Duty::Raid(12)).is_err());
}

#[test]
fn only_live_escorts_bring_home_stolen_goods() {
    let mut g = isolated();
    let before = g.stores;
    let pos = (56, 88);
    let source = 12;
    let mut w = g.field.take().unwrap();
    w.wave = 1;
    w.spawn(2, pos, true, source, Duty::Assault, pos);
    let k = w.units.len() - 1;
    let map = g.shared_terrain();
    w.steal(&mut g, &map, k);
    let haul = w.units[k].load;
    assert_eq!(haul, [27, 27, 27, 14]);
    for j in 0..4 {
        assert_eq!(before[j], g.stores[j] + haul[j]);
    }
    let id = w.units[k].id;
    w.shots.push(Shot {
        target: Target::Actor(id),
        from: at(pos),
        to: at(pos),
        red: false,
        power: 16000,
        heal: false,
        at: 1,
    });
    g.field = Some(w);
    g.field_ticks(1);
    let w = g.field.as_ref().unwrap();
    assert!(w.get(id).is_none());
    assert_eq!(w.stats.income, 0);
    assert_eq!(w.drops.len(), 1);
    let a = blue(&g)[0];
    g.command(&[a], Duty::Move(pos)).unwrap();
    g.advance(6, false);
    let w = g.field.as_ref().unwrap();
    assert_eq!(w.stats.recovered, 95);
    assert!(w.drops.is_empty());
    assert_eq!(w.stats.taken, 95);
    assert_eq!(w.stats.income, 0);
    g.advance(90, false);
    assert_eq!(g.field.as_ref().unwrap().stats.recovered, 95);
    assert!(g.validate());
}

#[test]
fn free_harvest_does_not_count_until_return_and_never_duplicates() {
    let mut g = isolated();
    let id = g
        .field
        .as_ref()
        .unwrap()
        .units
        .iter()
        .find(|u| u.kind == 2)
        .unwrap()
        .id;
    let original = g.enlisted();
    g.command(&[id, id], Duty::Collect(MILL)).unwrap();
    let mut loaded = false;
    for _ in 0..400 {
        g.field_ticks(1);
        if g.field.as_ref().unwrap().get(id).unwrap().cargo() != 0 {
            loaded = true;
            break;
        }
    }
    assert!(loaded);
    assert_eq!(g.record.gathered, 0);
    assert_eq!(g.record.delivered, 0);
    g.advance(30, false);
    assert_eq!(g.record.gathered, 1);
    assert_eq!(g.record.delivered, 100);
    assert_eq!(g.enlisted(), original);
    assert!(g.validate());
    g.advance(100, false);
    assert_eq!(g.record.delivered, 100);
}

#[test]
fn no_resurrection_even_if_heal_lands_on_same_tick() {
    let mut g = isolated();
    let w = g.field.as_mut().unwrap();
    let id = w.units[0].id;
    let pos = w.units[0].pos;
    for (power, heal) in [(5500, false), (5000, true), (5500, false), (4000, true)] {
        w.shots.push(Shot {
            from: pos,
            to: pos,
            red: !heal,
            target: Target::Actor(id),
            power,
            at: 1,
            heal,
        });
    }
    g.field_ticks(2);
    assert_eq!(g.record.losses, 1);
    assert_eq!(g.stationed[0], 15);
    assert!(g.field.as_ref().unwrap().get(id).is_none());
    assert!(g.command(&[id], Duty::Home).is_err());
    g.advance(90, false);
    assert!(g.field.as_ref().unwrap().get(id).is_none());
    assert_eq!(g.front.casualties, [1, 0, 0]);
}
#[test]
fn roster_cannot_spend_the_same_units_on_land_and_sea() {
    let mut g = isolated();
    let start = g.enlisted();
    let ids = blue(&g);
    let mut p = g.recommend(crate::sea::sea_id(1), Order::Gather, 0, None);
    p.crew = [14, 0, 1];
    assert!(g.check(p).is_ok());
    assert_eq!(g.command(&ids[0..6], Duty::Charge((45, 72))).unwrap(), 6);
    assert!(g.dispatch(p).is_err());
    p.crew = [10, 0, 1];
    g.dispatch(p).unwrap();
    assert_eq!(g.stationed[0], 0);
    assert_eq!(g.enlisted(), start);
    assert!(g.validate());
    g.train(0, 3).unwrap();
    g.advance(120, true);
    assert_eq!(g.enlisted(), start + 3);
    assert_eq!(g.stationed[0], 13);
    assert_eq!(g.field.as_ref().unwrap().deployed(), 6);
    assert!(g.validate());
}
#[test]
fn combat_step_and_base_repair_have_clear_boundaries() {
    let mut g = isolated();
    let w = g.field.as_mut().unwrap();
    w.hq_damage = 80_000;
    w.focus = 100;
    let before = g.stores;
    g.repair_gate().unwrap();
    assert!(g.repair_gate().is_err());
    assert_eq!(g.stores[1], before[1] - 45);
    assert_eq!(g.stores[2], before[2] - 35);
    g.field_skill(1).unwrap();
    assert!(g.field_skill(3).is_err());
    assert_eq!(g.field.as_ref().unwrap().focus, 0);
    g.field_ticks(199);
    assert!(g.repair_gate().is_err());
    g.field_ticks(1);
    g.repair_gate().unwrap();
    assert_eq!(g.field.as_ref().unwrap().hq_damage, 0);
    assert!(g.validate());
}
#[test]
fn interrupted_capture_does_not_award_experience() {
    let mut g = isolated();
    let p = g.recommend(MILL, Order::Claim, 0, None);
    g.dispatch(p).unwrap();
    g.advance(1, false);
    g.command(&blue(&g), Duty::Home).unwrap();
    g.advance(40, false);
    assert_eq!(g.experience[p.officer], 0);
    assert!(g.free(p.officer));
    assert_eq!(g.record.captures, 0);
    assert!(g.validate());
}
#[test]
fn reroute_crossing_columns_and_check_every_step() {
    for seed in [30, 31, 35, 43] {
        let mut g = fresh(seed);
        g.field.as_mut().unwrap().next_wave = 50_000;
        let ids = blue(&g);
        let n = g.enlisted();
        let end = g.terrain().landing((151, 123)).unwrap();
        g.command(&ids[..14], Duty::Move((163, 49))).unwrap();
        g.advance(9, false);
        g.command(&ids[..14], Duty::Move(end)).unwrap();
        let mut reached = false;
        for _ in 0..1300 {
            g.field_ticks(1);
            let w = g.field.as_ref().unwrap();
            for u in &w.units {
                assert!(g.terrain().reachable(grid(u.pos)));
                assert!(d2(u.prev, u.pos) <= 100);
            }
            let held = w.units.iter().filter(|u| u.duty == Duty::Hold).count();
            if held + g.record.losses as usize == 14 {
                eprintln!(
                    "reroute seed={seed} arrived={held} dead={}",
                    g.record.losses
                );
                assert!(held > 0);
                reached = true;
                break;
            }
        }
        assert!(
            reached,
            "seed={seed} stuck {:?}",
            g.field
                .as_ref()
                .unwrap()
                .units
                .iter()
                .filter(|u| matches!(u.duty, Duty::Move(_)))
                .map(|u| (u.id, grid(u.pos), u.slot))
                .collect::<Vec<_>>()
        );
        assert_eq!(g.enlisted() + g.record.losses, n);
        assert_eq!(
            g.record.losses,
            crate::combat::headcount(g.front.casualties)
        );
        assert!(g.validate());
    }
}

#[test]
fn shift_move_queues_are_bounded_and_interruptible() {
    let mut g = isolated();
    let ids = &blue(&g)[..8];
    let patrol = [
        (42, 90),
        (43, 96),
        (47, 97),
        (45, 101),
        (44, 105),
        (49, 102),
        (53, 100),
    ];
    for c in patrol {
        g.append_move(ids, Duty::Move(c)).unwrap();
    }
    let bytes = serde_json::to_vec(&g).unwrap();
    assert!(g.append_move(ids, Duty::Move((42, 73))).is_err());
    assert_eq!(bytes, serde_json::to_vec(&g).unwrap());
    let mut checkpoint: Game = serde_json::from_slice(&bytes).unwrap();
    g.advance(46, false);
    assert!(ids.iter().all(|&id| {
        let u = g.field.as_ref().unwrap().get(id).unwrap();
        u.route.is_empty() && u.duty == Duty::Hold && d2(u.pos, at(patrol[6])) <= 90 * 90
    }));
    checkpoint.advance(1, false);
    checkpoint.command(ids, Duty::Hold).unwrap();
    let pos = checkpoint.field.as_ref().unwrap().get(ids[0]).unwrap().pos;
    checkpoint.advance(10, false);
    let actor = checkpoint.field.as_ref().unwrap().get(ids[0]).unwrap();
    assert!(actor.route.is_empty());
    assert_eq!(actor.pos, pos);
    assert!(checkpoint.validate() && g.validate());
}
#[test]
fn untrusted_orders_and_invalid_saves_are_rejected() {
    let mut g = isolated();
    let ids = blue(&g);
    let before = serde_json::to_vec(&g).unwrap();
    for order in [
        Duty::Reserve,
        Duty::Move((-1, 4)),
        Duty::Move((0, 0)),
        Duty::Take(33),
        Duty::Take(0),
        Duty::Raid(32),
        Duty::Take(FORT),
        Duty::Hunt(ids[1]),
        Duty::Assault,
    ] {
        assert!(g.command(&ids, order).is_err());
    }
    assert_eq!(before, serde_json::to_vec(&g).unwrap());
    g.field.as_mut().unwrap().units[1].hp = u32::MAX;
    assert!(!g.validate());
}
#[test]
fn reserve_mobilization_and_hq_recovery_conserve_units() {
    let mut g = fresh(2389);
    let start = g.enlisted();
    for _ in 0..6 {
        g.advance(70, false);
        if g.field.as_ref().unwrap().defeated {
            g.regroup_harbor().unwrap();
        }
        assert_eq!(start + g.record.trained, g.enlisted() + g.record.losses);
        assert!(g.validate());
    }
}

#[test]
fn frontline_campaign_wins_with_economy_training_and_field_commands() {
    for hard in [false, true] {
        for winter in [false, true] {
            let mut g = Game::with_seed(hard, winter, 731097);
            g.enter_field();
            let start = g.enlisted();
            // Develop while away: the same passive-income and training path
            // used when reopening an active slot, with the front frozen.
            for i in [0, 6, 7, 7, 11, 11, 0, 6, 6, 7, 11, 9] {
                g.advance(2600, true);
                g.upgrade(i).unwrap();
                g.advance(600, true);
            }
            if winter && g.stationed[2] < 5 {
                g.train(2, 1).unwrap();
                g.advance(30, true);
            }
            for _ in 0..4 {
                let n = (g.bunks() - g.enlisted()).min(46);
                if n > 0 {
                    g.advance(4200, true);
                    g.train(0, n).unwrap();
                    g.advance(500, true);
                }
            }
            let ids: Vec<_> = g
                .field
                .as_ref()
                .unwrap()
                .units
                .iter()
                .filter(|u| u.kind == 0)
                .skip(52)
                .map(|u| u.id)
                .collect();
            assert!(ids.len() > 90);
            let objectives = if winter {
                vec![11, 4, 5, FORT]
            } else {
                vec![TOWN, STATION, FORT]
            };
            for i in objectives {
                g.command(&ids, Duty::Take(i)).unwrap();
                for _ in 0..194 {
                    if g.owns(i) {
                        break;
                    }
                    g.advance(1, false);
                    let w = g.field.as_ref().unwrap();
                    if w.focus >= 100 && w.buff_until <= w.step {
                        g.field_skill(0).unwrap();
                    }
                }
                let w = g.field.as_ref().unwrap();
                eprintln!(
                    "story: winter={winter} hard={hard} goal={i} reached={} step={} deployed={} lost={} red_alive={} base={} waves={}",
                    g.owns(i),
                    w.step,
                    w.deployed(),
                    g.record.losses,
                    w.red_count(),
                    w.gate(&g),
                    w.wave
                );
                assert!(
                    g.owns(i),
                    "active states {:?}",
                    w.units
                        .iter()
                        .filter(|u| matches!(u.duty, Duty::Take(_)))
                        .take(4)
                        .map(|u| (grid(u.pos), u.duty))
                        .collect::<Vec<_>>()
                );
                if winter && i == 11 {
                    let aid = g.recommend(11, Order::Relief, 0, None);
                    let eta = g.quote(aid).round_trip();
                    g.dispatch(aid).unwrap();
                    g.advance(eta, false);
                    assert!(g.rescued);
                }
                assert!(g.validate());
            }
            let w = g.field.as_ref().unwrap();
            let waves = w.wave;
            assert!(g.record.won_at.is_some());
            assert_eq!(g.record.losses + g.enlisted(), start + g.record.trained);
            assert!(w.red_count() == 0);
            g.advance(230, false);
            assert_eq!(g.field.as_ref().unwrap().wave, waves);
            assert!(g.validate());
        }
    }
}

#[test]
fn reload_with_in_flight_effects_keeps_exact_casualties_and_groups() {
    let mut g = fresh(731097);
    let ids = blue(&g);
    g.make_group(&ids[..10], 2).unwrap();
    for _ in 0..800 {
        g.field_ticks(1);
        if !g.field.as_ref().unwrap().shots.is_empty() {
            break;
        }
    }
    assert!(!g.field.as_ref().unwrap().shots.is_empty());
    let bytes = serde_json::to_vec(&g).unwrap();
    let mut copy: Game = serde_json::from_slice(&bytes).unwrap();
    assert!(copy.validate());
    assert_eq!(
        copy.field
            .as_ref()
            .unwrap()
            .units
            .iter()
            .filter(|u| u.group == 2)
            .count(),
        10
    );
    g.field_ticks(500);
    copy.field_ticks(3);
    copy.field_ticks(497);
    assert_eq!(
        serde_json::to_vec(&g).unwrap(),
        serde_json::to_vec(&copy).unwrap()
    );
    assert_eq!(g.record.losses + g.enlisted(), 29);
}
#[test]
fn after_defeat_no_hidden_orders_or_extra_time_pass() {
    let mut g = fresh(731097);
    let ids = blue(&g);
    g.command(&ids, Duty::Move((71, 114))).unwrap();
    g.advance(300, false);
    let bytes = serde_json::to_vec(&g).unwrap();
    assert!(g.field.as_ref().unwrap().defeated);
    assert!(g.command(&ids, Duty::Home).is_err());
    g.advance(50, false);
    assert_eq!(bytes, serde_json::to_vec(&g).unwrap());
    let before = g.record.losses;
    g.regroup_harbor().unwrap();
    assert_eq!(g.record.losses, before);
    g.advance(99, false);
    assert_eq!(g.field.as_ref().unwrap().red_count(), 0);
    g.advance(1, false);
    assert!(g.field.as_ref().unwrap().red_count() > 0);
    assert!(g.validate());
}
#[test]
fn mixed_window_commands_never_duplicate_crew_or_stall() {
    for seed in 0..8 {
        let mut g = fresh(seed + 513);
        let start = g.enlisted();
        for turn in 0..300 {
            let hash = crate::terrain::roll(seed as i32, turn, g.seed);
            if g.field.as_ref().unwrap().defeated {
                g.regroup_harbor().unwrap();
            }
            let site = 1 + (hash as usize % 12);
            let ids: Vec<_> = blue(&g)
                .into_iter()
                .filter(|&id| ((id + hash % 12) % 8) < 3)
                .collect();
            let c = ((hash % 198) as i32 + 21, ((hash >> 12) % 130) as i32 + 11);
            match (hash >> 8) % 12 {
                0 => {
                    let _ = g.command(&ids, Duty::Move(c));
                }
                1 => {
                    let _ = g.command(&ids, Duty::Charge(c));
                }
                2 => {
                    let _ = g.command(&ids, Duty::Take(site));
                }
                3 => {
                    let _ = g.command(&ids, Duty::Raid(site));
                }
                4 => {
                    let _ = g.command(&ids, Duty::Collect(site));
                }
                5 => {
                    let _ = g.command(&ids, Duty::Hold);
                }
                6 => {
                    let _ = g.train(0, 5);
                }
                7 => {
                    let _ = g.command(&ids, Duty::Home);
                }
                8 => {
                    let _ = g.append_move(&ids, Duty::Move(c));
                }
                9 => {
                    let _ = g.field_skill((hash % 4) as usize);
                }
                10 => {
                    let _ = g.dispatch(g.recommend(crate::sea::sea_id(1), Order::Gather, 0, None));
                }
                _ => {
                    if let Some(id) = g.field.as_ref().unwrap().threat().map(|u| u.id) {
                        let _ = g.command(&ids, Duty::Hunt(id));
                    }
                }
            }
            g.field_ticks(u64::from(hash % 26 + 2));
            if turn % 19 == 0 {
                g = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
            }
            assert!(g.validate(), "seed={seed} turn={turn}");
            assert_eq!(
                g.enlisted() + g.record.losses,
                start + g.record.trained + g.jobs[2].map_or(0, |j| j.count)
            );
        }
    }
}
