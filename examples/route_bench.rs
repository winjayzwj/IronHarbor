//! Same samples for all runs. Reports only geometry; no window or graphics calls.
use iron_harbor::game::Game;
use std::{hint::black_box, time::Instant};

fn main() {
    let g = Game::new(false);
    let _ = g.terrain();
    let mut runs = Vec::new();
    for _ in 0..7 {
        let start = Instant::now();
        let mut sum = 0.;
        for frame in 0..2000 {
            let phase = black_box((frame % 60) as f32 / 60.);
            for i in [4, 5, 8, 9] {
                let site = g.road(i);
                let n = (site.length() * 1.9 / 12.).ceil() as usize;
                for k in 1..n {
                    let pos = site.along((k as f32 + phase) / n as f32);
                    sum += black_box(pos.0 + pos.1);
                }
            }
        }
        black_box(sum);
        runs.push(start.elapsed().as_secs_f64() * 1e6 / 2000.);
    }
    runs.sort_by(f64::total_cmp);
    println!(
        "Four routes, median {:.2} microseconds/frame. All runs {runs:.2?}",
        runs[3]
    );
}
