use snake::board::{Ctx, Mode, Snake, State};
use snake::eval::{solo_reach, territory, territory_ex};

fn ctx() -> Ctx {
    Ctx::new(11, 11, Mode::Standard)
}

fn snake(ctx: &Ctx, cells: &[(i32, i32)]) -> Snake {
    Snake { body: cells.iter().map(|&(x, y)| ctx.idx(x, y)).collect(), health: 90, alive: true }
}

#[test]
fn food_distance_counts_contested_food_and_empty_board() {
    let c = ctx();
    let me = snake(&c, &[(0, 0), (0, 1), (0, 2)]);
    let opp = snake(&c, &[(9, 0), (9, 1), (9, 2)]);
    // Food right next to the opponent: theirs, 9 steps from us.
    let st = State { turn: 5, snakes: vec![me.clone(), opp.clone()], food: vec![c.idx(10, 0)] };
    let t = territory_ex(&c, &st, false, Some((3, false)));
    assert_eq!(t.food_dist[0], 999, "old term sees no owned food");
    assert_eq!(t.food_d0, 10 + 3);
    let st2 = State { turn: 5, snakes: vec![me, opp], food: vec![] };
    assert_eq!(territory_ex(&c, &st2, false, Some((3, false))).food_d0, 0);
}

#[test]
fn parity_and_solo_reach() {
    let c = ctx();
    let me = snake(&c, &[(5, 5), (5, 4), (5, 3)]);
    let st = State { turn: 5, snakes: vec![me], food: vec![] };
    let t = territory(&c, &st);
    assert_eq!(t.area[0], 121);
    assert_eq!(t.parity_area(0, 0), 121);
    // 61 even / 60 odd: bound 121, so no discount on an open board.
    assert_eq!(t.parity_area(0, 100), 121);
    assert_eq!(solo_reach(&c, &st, 0, 1000), 120);
}
