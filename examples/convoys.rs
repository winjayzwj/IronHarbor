//! Generate an isolated performance test save via normal production commands.
use iron_harbor::{
    game::{Game, Order},
    save::Writer,
    sea::sea_id,
};
fn main() {
    let dir = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!("convoy-run-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("fresh directory");
    let (w, mut b, _) = Writer::open(dir.clone()).unwrap();
    b.game = Game::with_seed(false, std::env::args().any(|a| a == "winter"), 731097);
    let game = &mut b.game;
    for _ in 0..2 {
        game.advance(450, false);
        let dt = game.project_time(0);
        game.upgrade(0).unwrap();
        game.advance(dt.into(), false);
    }
    let fight = std::env::args().any(|a| a == "fight");
    if std::env::args().any(|a| a == "fleet") {
        let first = game.recommend(sea_id(1), Order::Gather, 0, None);
        game.dispatch(first).unwrap();
        game.advance(180, false);
        game.shipyard(2).unwrap();
        b.view = sea_id(3);
        game.dispatch(game.recommend(
            b.view,
            if fight { Order::Claim } else { Order::Survey },
            0,
            None,
        ))
        .unwrap();
        for i in [1, 2, 4] {
            game.dispatch(game.recommend(sea_id(i), Order::Gather, 0, None))
                .unwrap();
        }
    } else {
        b.view = if fight { 12 } else { 4 };
        if fight {
            let order = game.recommend(12, Order::Raid, 0, None);
            game.dispatch(order).unwrap();
        }
        for i in [4, 5, 8, 9].into_iter().take(if fight { 3 } else { 4 }) {
            game.dispatch(game.recommend(i, Order::Survey, 0, None))
                .unwrap();
        }
    }
    assert_eq!(game.marches.len(), 4);
    assert!(game.validate());
    w.request(&b);
    drop(w);
    println!("{}", dir.display());
}
