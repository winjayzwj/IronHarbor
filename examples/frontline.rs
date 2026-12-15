//! Build an isolated, reproducible test campaign for a real GPUI window.
//! No actual save or home folder is read or changed.
use iron_harbor::{field::Duty, game::Game, save::Writer, world::*};
use std::time::Instant;
fn setup(mode: &str) -> Game {
    let mut g = Game::with_seed(false, mode == "winter", 731097);
    if mode == "crowd" {
        for i in [0, 6, 0, 6, 6] {
            g.advance(3000, false);
            g.upgrade(i).unwrap();
            g.advance(300, false);
        }
        for n in [50, 50, 42] {
            g.advance(3000, false);
            g.train(0, n).unwrap();
            g.advance(510, false);
        }
    }
    g.enter_field();
    let ids = g
        .field
        .as_ref()
        .unwrap()
        .units
        .iter()
        .map(|u| u.id)
        .collect::<Vec<_>>();
    match mode {
        "siege" => g.advance(44, false),
        "winter" | "intercept" => {
            g.command(&ids[..11], Duty::Take(MILL)).unwrap();
            g.advance(10, false);
        }
        "raid" => {
            g.command(&ids, Duty::Raid(12)).unwrap();
            g.advance(5, false);
        }
        "empty" => {
            g.command(&ids, Duty::Move((71, 114))).unwrap();
            g.advance(50, false);
        }
        "crowd" => {
            g.command(&ids, Duty::Move((172, 93))).unwrap();
        }
        _ => {}
    }
    assert!(g.validate());
    g
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args.iter().any(|s| s == "long") {
        let mut g = setup("crowd");
        let mut ticks = Vec::new();
        for _ in 0..1150 {
            let timer = Instant::now();
            g.field_ticks(1);
            ticks.push(timer.elapsed().as_secs_f32() * 1000.);
            if g.field.as_ref().unwrap().defeated {
                g.regroup_harbor().unwrap();
            }
        }
        let w = g.field.as_ref().unwrap();
        let lost = g.record.losses;
        let moving: Vec<_> = w
            .units
            .iter()
            .filter(|u| matches!(u.duty, Duty::Move(_)))
            .map(|u| (u.id, iron_harbor::field::grid(u.pos), u.slot))
            .collect();
        let there = w.units.iter().filter(|u| u.duty == Duty::Hold).count();
        ticks.sort_by(f32::total_cmp);
        println!(
            "171-unit traversal arrived={there} lost={lost} moving={} worst={:.2} p95={:.3} p99={:.3} >16ms={}",
            moving.len(),
            ticks.last().unwrap(),
            ticks[1092],
            ticks[1138],
            ticks.iter().filter(|&&n| n > 16.).count()
        );
        println!("remaining {:?}", moving.iter().take(12).collect::<Vec<_>>());
        assert!(g.validate());
        return;
    }
    if args.iter().any(|v| v == "bench") {
        for mode in ["intercept", "siege", "crowd"] {
            let g = setup(mode);
            let mut times = vec![];
            let mut first = vec![];
            for _ in 0..5 {
                let mut scenario = g.clone();
                for tick in 0..200 {
                    let start = Instant::now();
                    scenario.field_ticks(1);
                    let ms = start.elapsed().as_secs_f64() * 1000.;
                    if tick == 0 {
                        first.push(ms);
                    }
                    times.push(ms);
                }
                assert!(scenario.validate());
            }
            times.sort_by(f64::total_cmp);
            first.sort_by(f64::total_cmp);
            println!(
                "{mode} units={} ticks={} median={:.4} p95={:.4} p99={:.4} max={:.3} first={:.3} >8ms={} >16ms={} total={:.1}",
                g.field.as_ref().unwrap().units.len(),
                times.len(),
                times[500],
                times[950],
                times[990],
                times[999],
                first[2],
                times.iter().filter(|&&v| v > 8.).count(),
                times.iter().filter(|&&v| v > 16.).count(),
                times.iter().sum::<f64>()
            );
        }
        return;
    }
    let dir = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!("frontline-test-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("fresh test folder");
    let (w, mut b, _) = Writer::open(dir.clone()).unwrap();
    b.game = setup(args.get(1).map_or("new", String::as_str));
    b.view = HOME;
    b.paused = args.iter().any(|s| s == "paused");
    w.request(&b);
    drop(w);
    println!("{}", dir.display());
}
