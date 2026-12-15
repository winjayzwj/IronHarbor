use crate::{combat::*, game::*, sea::*, world::*};

fn coast(hard: bool) -> Game {
    Game::with_seed(hard, false, 0xb455)
}

#[test]
fn fleet_routes_run_in_open_water() {
    let map = image::load_from_memory(include_bytes!("../assets/ocean.png"))
        .unwrap()
        .to_rgb8();
    assert_eq!(map.dimensions(), (1536, 1024));
    let mut errors = Vec::new();
    for i in 1..PORTS_N {
        let lane = &LANES[i];
        assert_eq!(lane.along(0.), PORTS[0].pier);
        assert_eq!(lane.along(1.), PORTS[i].pier);
        let samples = lane.length().ceil() as usize;
        // A blue-channel majority separates the ocean from cliff faces and trees.
        // White spray, breaking surf and tiny gulls can occupy a few pixels.
        let mut land = Vec::new();
        for j in 0..=samples {
            let (x, y) = lane.along(j as f32 / samples as f32);
            let x = x.round() as u32;
            let y = y.round() as u32;
            let [r, g, b] = map.get_pixel(x, y).0;
            if b <= r || b <= g {
                land.push((x, y));
            }
        }
        eprintln!("{} · {}/{} px", PORTS[i].name, land.len(), samples);
        if land.len() * 100 > samples {
            errors.push((
                PORTS[i].name,
                land.len(),
                samples,
                land.into_iter().step_by(6).collect::<Vec<_>>(),
            ));
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
}
#[test]
fn disjoint_ports_and_routes_only_accept_legal_orders() {
    let mut g = coast(false);
    let start = serde_json::to_vec(&g).unwrap();
    assert_eq!(g.orders(COUNT), &[]);
    for (i, port) in PORTS.iter().enumerate().skip(1) {
        let site = sea_id(i);
        assert_ne!(g.exchange_good(i), port.specialty);
        let legal = g.orders(site);
        assert_eq!(legal.is_empty(), i > 3);
        for order in [
            Order::Claim,
            Order::Survey,
            Order::Guard,
            Order::Raid,
            Order::Relief,
            Order::Gather,
        ] {
            if legal.contains(&order) {
                continue;
            }
            assert!(
                g.dispatch(Plan {
                    dest: site,
                    order,
                    officer: 0,
                    crew: [1, 1, 1],
                    span: 0
                })
                .is_err()
            );
        }
    }
    let mut invalid = g.recommend(sea_id(1), Order::Gather, 0, None);
    for id in [COUNT, END, usize::MAX] {
        invalid.dest = id;
        assert!(g.dispatch(invalid).is_err());
    }
    assert_eq!(start, serde_json::to_vec(&g).unwrap());
}

#[test]
fn port_trade_uses_escrow_and_only_pays_at_home() {
    for span in 0..=2 {
        let mut g = coast(false);
        let p = g.recommend(sea_id(1), Order::Gather, span, None);
        let q = g.quote(p);
        let manifest = g.manifest(p);
        let stock = g.stores;
        let crew = g.stationed;
        let income = g.income();
        g.dispatch(p).unwrap();
        for (k, store) in stock.into_iter().enumerate() {
            assert_eq!(g.stores[k], store - q.cost[k]);
        }
        let id = g.marches[0].id;
        assert_eq!(g.marches[0].carried, manifest);
        assert!(g.divert(id, Passage::Tow).is_err());
        g.advance((q.travel / 2).into(), false);
        assert!(g.divert(id, Passage::Tow).is_ok());
        assert!(g.divert(id, Passage::Current).is_err());
        g.advance((q.travel - q.travel / 2 + q.work).into(), false);
        assert!(g.ocean.ports[1].joined);
        assert_eq!(g.ocean.tickets, 0);
        assert_eq!(g.income()[1], income[1] + PORTS[1].rate);
        assert_eq!(g.marches[0].carried, q.haul);
        assert_eq!(g.marches[0].until - g.time, u64::from(q.travel + 16));
        assert!(g.recall(id).is_err());
        let n = g.marches[0].until - g.time;
        g.advance(n, true);
        assert!(g.marches.is_empty());
        assert_eq!(g.stationed, crew);
        assert_eq!(g.ocean.supplies, q.haul.iter().sum::<u32>());
        assert_eq!(
            (g.ocean.tickets, g.ocean.voyages, g.ocean.ports[1].calls),
            (4, 1, 1)
        );
        assert_eq!(g.check(p), Err("港口正在补货"));
        g.advance(70, true);
        let q2 = g.quote(p);
        g.dispatch(p).unwrap();
        g.advance(q2.round_trip(), true);
        assert_eq!((g.ocean.tickets, g.ocean.voyages), (5, 2));
        assert!(g.validate());
    }
}

#[test]
fn interrupted_trade_returns_unsold_goods_but_no_tickets() {
    for work in [false, true] {
        let mut g = coast(false);
        let p = g.recommend(sea_id(2), Order::Gather, 1, None);
        let crew = g.stationed;
        g.dispatch(p).unwrap();
        let id = g.marches[0].id;
        let before = g.stores;
        let q = g.marches[0].quote;
        let eta = g.marches[0].until;
        g.advance((q.travel / 2).into(), false);
        g.divert(id, Passage::Current).unwrap();
        assert_eq!(g.marches[0].until, eta);
        assert_eq!(g.marches[0].quote.travel, q.travel * 7 / 10);
        if work {
            g.advance(eta - g.time + 1, false);
        }
        let pos = g.marches[0].position(g.time as f64);
        g.recall(id).unwrap();
        assert_eq!(g.marches[0].position(g.time as f64), pos);
        assert_eq!(g.marches[0].carried, g.manifest(p));
        let back = g.marches[0].until;
        g.advance(back - g.time, true);
        for (k, store) in before.into_iter().enumerate() {
            let added = u64::from(g.income()[k]) * back / 60;
            let oil = if k == 3 { 8 } else { 0 };
            assert_eq!(g.stores[k], store + added as u32 + g.manifest(p)[k] - oil);
        }
        assert_eq!(g.ocean.total(), 0);
        assert_eq!(g.record.delivered, 0);
        assert_eq!(g.stationed, crew);
        assert_eq!(g.experience[p.officer], 0);
        assert_eq!((g.ocean.tickets, g.ocean.voyages), (0, 0));
        assert!(g.validate());
    }
}

#[test]
fn partial_losses_survive_a_retreat_and_then_replenish() {
    let mut g = coast(false);
    let p = g.recommend(sea_id(3), Order::Claim, 0, None);
    let enemy = g.site_force(p.dest, g.time);
    let old = g.enlisted();
    g.dispatch(p).unwrap();
    let id = g.marches[0].id;
    g.advance(g.marches[0].until + 4, false);
    let current = g.live_at(p.dest).unwrap().line;
    assert_ne!(current[1].dead(), [0; 3]);
    g.withdraw(id).unwrap();
    assert!(g.withdraw(id).is_err());
    assert_eq!(g.site_force(p.dest, g.time).start, current[1].alive());
    assert_eq!(g.site_force(p.dest, g.time + 600).start, enemy.start);
    assert!(g.ocean.enemy(3));
    assert!(g.validate());
    g.advance(120, false);
    assert_eq!(g.enlisted() + headcount(current[0].dead()), old);
    assert_eq!(g.ocean.tickets, 0);
    assert_eq!(g.front.enemy_lost, current[1].dead());
    assert_eq!(g.record.losses, headcount(current[0].dead()));
}

#[test]
fn every_officer_spends_once_and_repairs_never_resurrect() {
    for officer in 0..4 {
        for seed in 0..96 {
            let mut b = Battle::new(
                1,
                sea_id(5),
                Kind::Claim,
                officer,
                1,
                seed,
                [Force::new([22, 7, 4], 290), Force::new([19, 8, 4], 260)],
            );
            b.line[0].hp = [180_501, 0, 27_976];
            b.line[0].morale = 69;
            b.focus = 3;
            let initial = b.line;
            let mut plain = b.clone();
            plain.tick();
            b.special = true;
            b.tick();
            let r = &b.rounds[0];
            assert!(r.special);
            assert!(r.focus == 1 || r.focus == 2);
            assert!(!b.special);
            for k in 0..3 {
                assert_eq!(
                    b.line[0].hp[k] + r.damage[0][k],
                    initial[0].hp[k] + r.restored[k]
                );
                assert_eq!(b.line[0].alive()[k] + r.fallen[0][k], initial[0].alive()[k]);
                assert!(initial[0].hp[k] + r.restored[k] <= initial[0].alive()[k] * HP[k]);
            }
            match officer {
                0 => assert!(b.line[1].left() < plain.line[1].left()),
                1 => assert!(b.line[0].left() > plain.line[0].left()),
                2 => assert_eq!(r.restored, [9499, 0, 24]),
                _ => assert!(b.line[1].morale < plain.line[1].morale),
            }
            b.tick();
            assert!(!b.rounds[1].special);
        }
    }
}

#[test]
fn sea_and_land_share_officers_but_never_mix_combat_or_rewards() {
    let mut g = coast(false);
    let sea = g.recommend(sea_id(3), Order::Claim, 0, None);
    g.dispatch(sea).unwrap();
    let id = g.marches[0].id;
    let mut land = g.recommend(MILL, Order::Claim, 0, None);
    assert_ne!(land.officer, sea.officer);
    let both = g.enlisted();
    let chosen = land.officer;
    land.officer = sea.officer;
    assert!(g.dispatch(land).is_err());
    land.officer = chosen;
    g.dispatch(land).unwrap();
    g.advance(g.marches[0].until, false);
    assert!(g.signal(id).is_err());
    for _ in 0..2 {
        let counter = g.live_at(sea.dest).unwrap().intent().counter();
        g.change_order(id, Some(counter)).unwrap();
        g.advance(INTERVAL, false);
    }
    assert!(g.signal(id).is_ok());
    assert!(g.signal(id).is_err());
    g.rally(id).unwrap();
    assert!(g.validate());
    let mut restored: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    let mut offline = g.clone();
    g.advance(110, false);
    for _ in 0..110 {
        restored.advance(1, false);
        assert!(restored.validate());
    }
    offline.advance(110, true);
    assert_eq!(
        serde_json::to_vec(&g).unwrap(),
        serde_json::to_vec(&restored).unwrap()
    );
    assert_eq!(g.front.history, offline.front.history);
    assert_eq!(g.enlisted() + g.record.losses, both);
    assert_eq!(g.front.history.len(), 2);
    assert!(g.front.get(id).unwrap().rounds[2].special);
    assert!(g.validate() && offline.validate());
    assert_eq!(g.ocean.total(), 1);
    assert_eq!(g.ocean.tickets, 3);
    assert!(g.marches.is_empty());
}

#[test]
fn all_eleven_destinations_are_winnable_without_editing_the_game() {
    for hard in [false, true] {
        for winter in [false, true] {
            let mut g = Game::with_seed(hard, winter, 0xba7);
            let initial = g.enlisted();
            // Only use commands available in the UI. Allow production time between upgrades.
            for k in [0, 6, 7, 7] {
                g.advance(1800, false);
                g.upgrade(k).unwrap();
                g.advance(300, false);
            }
            let mut route_income = [0; 4];
            for i in 1..PORTS_N {
                assert_eq!(g.ocean.locked_by(i), None);
                assert!(!g.ocean.ports[i].joined);
                let dest = sea_id(i);
                if g.ocean.enemy(i) {
                    let left = g.bunks() - g.enlisted();
                    for batch in [left.min(50), left.saturating_sub(50)] {
                        if batch > 0 {
                            g.advance(2400, false);
                            g.train(0, batch).unwrap();
                            g.advance(500, false);
                        }
                    }
                    let scout = g.recommend(dest, Order::Survey, 0, None);
                    let was = g.defense(dest);
                    g.dispatch(scout).unwrap();
                    g.advance(140, false);
                    assert_eq!(g.defense(dest), was * 4 / 5);
                }
                let plan = g.recommend(dest, g.orders(dest)[0], 0, None);
                let q = g.quote(plan);
                let preview = plan.order.battle().then(|| g.forecast(plan));
                g.dispatch(plan).unwrap();
                g.advance(q.round_trip(), false);
                if let Some(preview) = preview {
                    let actual = &g.front.history[0];
                    assert_eq!(actual.rounds, preview.rounds);
                    assert_eq!(
                        actual.outcome,
                        Some(ResultKind::Win),
                        "port={i} hard={hard} winter={winter}"
                    );
                    assert_eq!(actual.field, Field::place(dest, winter));
                    assert!(actual.cargo.iter().sum::<u32>() <= q.load);
                }
                let port = PORTS[i];
                route_income[port.specialty] += port.rate;
                assert!(g.marches.is_empty());
                assert_eq!(g.ocean.total(), i);
                assert_eq!(g.ocean.tickets, 3 * i as u32);
                assert_eq!(
                    g.sea_income(),
                    if i == LAST {
                        route_income.map(|n| n * 3 / 2)
                    } else {
                        route_income
                    }
                );
                assert_eq!(g.enlisted() + g.record.losses, initial + g.record.trained);
                assert_eq!(g.ocean.voyages as usize, i);
                assert!(g.validate(), "port={i}");
            }
            assert_eq!(g.front.history.len(), 6);
            for c in 0..3 {
                g.shipyard(c).unwrap();
            }
            assert_eq!(g.ocean.fittings, [1; 3]);
            assert_eq!(g.ocean.tickets, 24);
            assert!(g.validate());
        }
    }
}

#[test]
fn fittings_have_caps_and_the_price_and_time_lock_at_departure() {
    let mut g = coast(false);
    assert!(g.shipyard(0).is_err());
    g.ocean.tickets = 54;
    let p = g.recommend(sea_id(1), Order::Gather, 0, None);
    let q = g.quote(p);
    g.dispatch(p).unwrap();
    for i in 0..3 {
        for _ in 0..3 {
            g.shipyard(i).unwrap();
        }
        assert!(g.shipyard(i).is_err());
    }
    assert_eq!(g.ocean.tickets, 0);
    assert_eq!(g.marches[0].quote.travel, q.travel);
    assert_eq!(g.marches[0].quote.load, q.load);
    assert!(g.quote(p).travel < q.travel);
    assert!(g.quote(p).load > q.load);
    let plan = g.recommend(sea_id(3), Order::Claim, 0, None);
    g.dispatch(plan).unwrap();
    g.advance(g.marches[1].until, false);
    let b = g.live_at(plan.dest).unwrap();
    let id = b.id;
    assert_eq!(b.focus, 3);
    g.signal(id).unwrap();
    g.advance(2, false);
    assert!(g.front.get(id).unwrap().rounds[0].special);
    assert!(g.validate());
}
#[test]
fn field_events_only_reward_the_matching_order_on_the_correct_round() {
    for field in [
        Field::Valley,
        Field::Port,
        Field::Rail,
        Field::Snow,
        Field::Dunes,
        Field::Jungle,
    ] {
        let event = field.opening().unwrap();
        let mut b = Battle::new(
            1,
            MILL,
            Kind::Claim,
            0,
            2,
            173,
            [Force::new([16, 4, 3], 190), Force::new([16, 4, 3], 190)],
        );
        b.field = field;
        for _ in 0..2 {
            assert_eq!(b.opportunity(), None);
            b.tick();
            assert!(!b.rounds.last().unwrap().opening);
        }
        assert_eq!(b.opportunity(), Some(event));
        b.choice = Some(event.tactic);
        let mut plain = b.clone();
        plain.field = Field::Legacy;
        plain.tick();
        b.tick();
        let r = &b.rounds[2];
        assert!(r.opening);
        assert!(b.opportunity().is_none());
        let eligible = r.orders.map(|m| m == event.tactic);
        let baseline = &plain.rounds[2];
        for side in 0..2 {
            let amount = headcount(r.damage[side]);
            let normal = headcount(baseline.damage[side]);
            match event.bonus {
                Perk::Cover(k) => assert_eq!(
                    amount,
                    if eligible[side] {
                        normal * (100 - k) / 100
                    } else {
                        normal
                    }
                ),
                Perk::Momentum(k) => assert_eq!(
                    amount,
                    if eligible[1 - side] {
                        normal * (100 + k) / 100
                    } else {
                        normal
                    }
                ),
                Perk::Spirit(_) if eligible[side] => {
                    assert!(r.after[side].morale > baseline.after[side].morale)
                }
                _ => {}
            }
        }
        assert!(b.sound_state());
    }
}

#[test]
fn casualties_and_repairs_balance_through_twenty_thousand_battles() {
    let mut ticks = 0;
    for seed in 0..20_000 {
        let mut b = crate::drill::Drill::start(seed % 6, seed % 4, false).battle;
        b.seed = seed as u32 * 7951;
        let mut lost = [[0; 3]; 2];
        for n in 0..MAX_ROUNDS {
            if b.outcome.is_some() {
                break;
            }
            b.choice = Some(if seed % 4 == 0 {
                b.intent().counter()
            } else {
                Move::ALL[(n + seed) % 3]
            });
            if b.focus == 3 {
                b.queue_signal().unwrap();
            }
            if n == seed % 10 {
                b.queue_rally().unwrap();
            }
            let previous = b.line;
            b.tick();
            ticks += 1;
            let r = b.rounds.last().unwrap();
            for s in 0..2 {
                for k in 0..3 {
                    lost[s][k] += r.fallen[s][k];
                    assert_eq!(
                        previous[s].hp[k] + if s == 0 { r.restored[k] } else { 0 },
                        b.line[s].hp[k] + r.damage[s][k]
                    );
                    assert_eq!(lost[s][k] + b.line[s].alive()[k], b.line[s].start[k]);
                }
            }
        }
        assert!(b.outcome.is_some() && b.sound_state());
        let before = b.clone();
        b.tick();
        assert_eq!(b, before);
    }
    eprintln!("battles=20000 rounds={ticks}");
}

#[test]
fn invalid_ledgers_cannot_reintroduce_losses() {
    let mut b = crate::drill::Drill::start(3, 2, false).battle.simulate();
    assert!(b.sound_state());
    b.rounds[0].fallen[0][0] += 1;
    assert!(!b.sound_state());
    b.rounds[0].fallen[0][0] -= 1;
    b.rounds[1].restored[0] = u32::MAX;
    assert!(!b.sound_state());
    let mut g = coast(false);
    g.ocean.ports[11].joined = true;
    assert!(!g.validate());
    g.ocean.ports[11].joined = false;
    g.ocean.voyages = 1;
    assert!(!g.validate());
    g.ocean.voyages = 0;
    g.ocean.fittings[1] = 4;
    assert!(!g.validate());
}
#[test]
fn exact_round_cursor_matches_cumulative_losses() {
    let mut b = crate::drill::Drill::start(5, 2, false).battle;
    for n in 0..MAX_ROUNDS {
        if b.outcome.is_some() {
            break;
        }
        if n == 3 {
            b.queue_signal().unwrap();
        }
        b.tick();
    }
    let original = serde_json::to_vec(&b).unwrap();
    assert_eq!(b.lines_after(0), b.initial());
    for k in (1..=b.rounds.len()).rev() {
        for side in 0..2 {
            let mut sum = [0; 3];
            for r in &b.rounds[..k] {
                sum = std::array::from_fn(|i| sum[i] + r.fallen[side][i]);
            }
            assert_eq!(b.lines_after(k)[side].dead(), sum);
        }
    }
    assert_eq!(b.lines_after(usize::MAX), b.line);
    assert_eq!(serde_json::to_vec(&b).unwrap(), original);
}
#[test]
fn altered_manifest_is_rejected_at_every_leg() {
    let mut g = coast(false);
    let p = g.recommend(sea_id(1), Order::Gather, 0, None);
    g.dispatch(p).unwrap();
    for phase in [Leg::Out, Leg::Work, Leg::Back] {
        assert_eq!(g.marches[0].leg, phase);
        assert!(g.validate());
        let mut bad = g.clone();
        bad.marches[0].carried[0] += 1;
        assert!(!bad.validate());
        g.advance(g.marches[0].until - g.time, false);
    }
    assert_eq!(g.ocean.voyages, 1);
}
