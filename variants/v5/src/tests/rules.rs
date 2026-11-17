//! Rule tests ported from the official Go engine (reference/rules/*_test.go) plus extra
//! edge cases, run against board.rs (State::advance and its stages) and sim.rs.
//! Go test names are given in the comments so each case can be traced back.

use snake::board::{Ctx, Dir, Mode, Snake, State};
use snake::sim::{royale_hazards, setup, spawn_food, Rng};

use Dir::{Down, Left, Right, Up};

fn ctx(w: i32, h: i32, mode: Mode) -> Ctx {
    Ctx::new(w, h, mode)
}

fn pts(c: &Ctx, p: &[(i32, i32)]) -> Vec<u16> {
    p.iter().map(|&(x, y)| c.idx(x, y)).collect()
}

fn sn(c: &Ctx, body: &[(i32, i32)], health: i32) -> Snake {
    Snake { body: pts(c, body), health, alive: true }
}

fn dead_sn() -> Snake {
    Snake { body: vec![], health: 100, alive: false }
}

fn st(snakes: Vec<Snake>, food: Vec<u16>) -> State {
    State { turn: 0, snakes, food }
}

fn body(c: &Ctx, s: &Snake) -> Vec<(i32, i32)> {
    s.body.iter().map(|&i| c.xy(i)).collect()
}

fn food(c: &Ctx, s: &State) -> Vec<(i32, i32)> {
    s.food.iter().map(|&i| c.xy(i)).collect()
}

// ---------------------------------------------------------------- standard_test.go

#[test]
fn standard_case_move_eat_and_grow() {
    // standardCaseMoveEatAndGrow
    let c = ctx(10, 10, Mode::Standard);
    let mut s = st(
        vec![sn(&c, &[(1, 1), (1, 2)], 100), sn(&c, &[(3, 4), (3, 3)], 100), dead_sn()],
        pts(&c, &[(0, 0), (1, 0)]),
    );
    s.advance(&c, &[Down, Up, Left]);
    assert_eq!(body(&c, &s.snakes[0]), vec![(1, 0), (1, 1), (1, 1)]);
    assert_eq!(s.snakes[0].health, 100);
    assert!(s.snakes[0].alive);
    assert_eq!(body(&c, &s.snakes[1]), vec![(3, 5), (3, 4)]);
    assert_eq!(s.snakes[1].health, 99);
    assert!(!s.snakes[2].alive);
    assert_eq!(food(&c, &s), vec![(0, 0)]);
    assert_eq!(s.turn, 1);
}

#[test]
fn standard_move_and_collide_mad() {
    // standardMoveAndCollideMAD: equal snakes run into each other's neck; both die.
    let c = ctx(10, 10, Mode::Standard);
    let mut s = st(vec![sn(&c, &[(1, 1), (2, 1)], 99), sn(&c, &[(1, 2), (2, 2)], 99)], vec![]);
    s.advance(&c, &[Up, Down]);
    assert_eq!(body(&c, &s.snakes[0]), vec![(1, 2), (1, 1)]);
    assert_eq!(body(&c, &s.snakes[1]), vec![(1, 1), (1, 2)]);
    assert_eq!(s.snakes[0].health, 98);
    assert!(!s.snakes[0].alive && !s.snakes[1].alive);
}

#[test]
fn eating_on_last_move() {
    // TestEatingOnLastMove: health 1 snake survives by eating; the other starves.
    let c = ctx(10, 10, Mode::Standard);
    let mut s = st(
        vec![sn(&c, &[(0, 2), (0, 1), (0, 0)], 1), sn(&c, &[(3, 2), (3, 3), (3, 4)], 1)],
        pts(&c, &[(0, 3), (9, 9)]),
    );
    s.advance(&c, &[Up, Down]);
    assert!(s.snakes[0].alive);
    assert_eq!(body(&c, &s.snakes[0]), vec![(0, 3), (0, 2), (0, 1), (0, 1)]);
    assert_eq!(s.snakes[0].health, 100);
    assert!(!s.snakes[1].alive);
    assert_eq!(s.snakes[1].health, 0);
    assert_eq!(body(&c, &s.snakes[1]), vec![(3, 1), (3, 2), (3, 3)]);
    assert_eq!(food(&c, &s), vec![(9, 9)]);
}

#[test]
fn head_to_head_on_food_equal() {
    // TestHeadToHeadOnFood case 1: both eat (grow, full health) then both die; food is gone.
    let c = ctx(10, 10, Mode::Standard);
    let mut s = st(
        vec![sn(&c, &[(0, 2), (0, 1), (0, 0)], 10), sn(&c, &[(0, 4), (0, 5), (0, 6)], 10)],
        pts(&c, &[(0, 3), (9, 9)]),
    );
    s.turn = 41;
    s.advance(&c, &[Up, Down]);
    assert_eq!(body(&c, &s.snakes[0]), vec![(0, 3), (0, 2), (0, 1), (0, 1)]);
    assert_eq!(body(&c, &s.snakes[1]), vec![(0, 3), (0, 4), (0, 5), (0, 5)]);
    assert_eq!(s.snakes[0].health, 100);
    assert!(!s.snakes[0].alive && !s.snakes[1].alive);
    assert_eq!(food(&c, &s), vec![(9, 9)]);
    assert_eq!(s.turn, 42);
}

#[test]
fn head_to_head_on_food_longer_wins() {
    // TestHeadToHeadOnFood case 2: the longer snake survives and has grown.
    let c = ctx(10, 10, Mode::Standard);
    let mut s = st(
        vec![sn(&c, &[(0, 2), (0, 1), (0, 0)], 10), sn(&c, &[(0, 4), (0, 5), (0, 6), (0, 7)], 10)],
        pts(&c, &[(0, 3), (9, 9)]),
    );
    s.advance(&c, &[Up, Down]);
    assert!(!s.snakes[0].alive);
    assert!(s.snakes[1].alive);
    assert_eq!(body(&c, &s.snakes[1]), vec![(0, 3), (0, 4), (0, 5), (0, 6), (0, 6)]);
    assert_eq!(s.snakes[1].health, 100);
    assert_eq!(food(&c, &s), vec![(9, 9)]);
}

#[test]
fn regression_issue_19_eliminated_snakes_dont_block() {
    // TestRegressionIssue19: a dead snake's body lying across the board blocks nobody.
    let c = ctx(10, 10, Mode::Standard);
    let ghost = Snake {
        body: pts(&c, &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 4), (0, 5), (0, 6)]),
        health: 0,
        alive: false,
    };
    let mut s = st(
        vec![sn(&c, &[(0, 2), (0, 1), (0, 0)], 100), sn(&c, &[(0, 5), (0, 6), (0, 7)], 100), ghost],
        pts(&c, &[(9, 9)]),
    );
    s.advance(&c, &[Up, Down, Up]);
    assert!(s.snakes[0].alive && s.snakes[1].alive);
    assert_eq!(body(&c, &s.snakes[0]), vec![(0, 3), (0, 2), (0, 1)]);
    assert_eq!(body(&c, &s.snakes[1]), vec![(0, 4), (0, 5), (0, 6)]);
    assert_eq!(s.snakes[0].health, 99);
    assert_eq!(body(&c, &s.snakes[2]).len(), 7);
    assert_eq!(food(&c, &s), vec![(9, 9)]);
}

#[test]
fn move_snakes_sequence() {
    // TestMoveSnakes (on a board big enough for its coordinates); dead snakes don't move.
    let c = ctx(30, 230, Mode::Standard);
    let mut s = st(
        vec![
            sn(&c, &[(10, 110), (11, 110)], 111),
            sn(&c, &[(23, 220), (22, 220), (21, 220), (20, 220)], 222),
            Snake { body: pts(&c, &[(0, 0)]), health: 1, alive: false },
        ],
        vec![],
    );
    let steps: [(Dir, &[(i32, i32)], Dir, &[(i32, i32)]); 5] = [
        (Down, &[(10, 109), (10, 110)], Up, &[(23, 221), (23, 220), (22, 220), (21, 220)]),
        (Right, &[(11, 109), (10, 109)], Left, &[(22, 221), (23, 221), (23, 220), (22, 220)]),
        (Right, &[(12, 109), (11, 109)], Left, &[(21, 221), (22, 221), (23, 221), (23, 220)]),
        (Right, &[(13, 109), (12, 109)], Left, &[(20, 221), (21, 221), (22, 221), (23, 221)]),
        (Down, &[(13, 108), (13, 109)], Up, &[(20, 222), (20, 221), (21, 221), (22, 221)]),
    ];
    for (m1, e1, m2, e2) in steps {
        let oob = s.move_stage(&c, &[m1, m2, Down]);
        assert!(oob.iter().all(|&b| !b));
        assert_eq!(body(&c, &s.snakes[0]), e1.to_vec());
        assert_eq!(body(&c, &s.snakes[1]), e2.to_vec());
        assert_eq!(body(&c, &s.snakes[2]), vec![(0, 0)]);
        assert_eq!(s.snakes[0].health, 111);
    }
}

#[test]
fn reduce_snake_health() {
    // TestReduceSnakeHealth: -1 per turn, no clamping without hazards, dead snakes untouched.
    let c = ctx(10, 10, Mode::Standard);
    let mut s = st(
        vec![
            sn(&c, &[(0, 0), (0, 1)], 99),
            sn(&c, &[(5, 8), (6, 8), (7, 8)], 2),
            Snake { body: pts(&c, &[(0, 0), (0, 1)]), health: 50, alive: false },
        ],
        vec![],
    );
    let no_oob = [false; 16];
    for (a, b) in [(98, 1), (97, 0), (96, -1), (95, -2)] {
        s.damage_stage(&c, &no_oob);
        assert_eq!((s.snakes[0].health, s.snakes[1].health, s.snakes[2].health), (a, b, 50));
    }
}

/// Run only the elimination stage on a hand-made post-move board.
fn eliminate(c: &Ctx, snakes: Vec<Snake>, oob: &[usize]) -> Vec<bool> {
    let mut s = st(snakes, vec![]);
    let mut dead = [false; 16];
    for &i in oob {
        dead[i] = true;
    }
    s.eliminate_stage(&mut dead);
    let _ = c;
    s.snakes.iter().map(|x| x.alive).collect()
}

#[test]
fn maybe_eliminate_snakes() {
    // TestMaybeEliminateSnakes (alive flags; we don't track causes).
    let c = ctx(10, 10, Mode::Standard);
    // Single starvation (health 0)
    assert_eq!(eliminate(&c, vec![sn(&c, &[(1, 1)], 0)], &[]), vec![false]);
    // Not eliminated
    assert_eq!(eliminate(&c, vec![sn(&c, &[(1, 1)], 1)], &[]), vec![true]);
    // Out of bounds (we flag it from the move stage)
    assert_eq!(eliminate(&c, vec![sn(&c, &[(0, 1)], 1)], &[0]), vec![false]);
    // Self collision
    assert_eq!(eliminate(&c, vec![sn(&c, &[(0, 0), (0, 1), (0, 0)], 1)], &[]), vec![false]);
    // Multiple separate deaths
    assert_eq!(
        eliminate(&c, vec![sn(&c, &[(0, 0), (0, 1), (0, 0)], 1), sn(&c, &[(5, 1)], 1)], &[1]),
        vec![false, false]
    );
    // Other collision
    assert_eq!(
        eliminate(
            &c,
            vec![sn(&c, &[(0, 2), (0, 3), (0, 4)], 1), sn(&c, &[(0, 0), (0, 1), (0, 2)], 1)],
            &[]
        ),
        vec![false, true]
    );
    // All eliminated head 2 head (3 equal snakes)
    assert_eq!(
        eliminate(&c, vec![sn(&c, &[(1, 1)], 1), sn(&c, &[(1, 1)], 1), sn(&c, &[(1, 1)], 1)], &[]),
        vec![false, false, false]
    );
    // One snake wins head 2 head
    assert_eq!(
        eliminate(
            &c,
            vec![
                sn(&c, &[(1, 1), (0, 1)], 1),
                sn(&c, &[(1, 1), (1, 2), (1, 3)], 1),
                sn(&c, &[(1, 1)], 1)
            ],
            &[]
        ),
        vec![false, true, false]
    );
    // All snakes body eliminated (body collision takes priority over head-to-head)
    assert_eq!(
        eliminate(
            &c,
            vec![
                sn(&c, &[(4, 4), (3, 3)], 1),
                sn(&c, &[(3, 3), (2, 2)], 1),
                sn(&c, &[(2, 2), (1, 1)], 1),
                sn(&c, &[(1, 1), (4, 4)], 1),
                sn(&c, &[(4, 4)], 1),
            ],
            &[]
        ),
        vec![false; 5]
    );
    // All snakes eliminated head 2 head (4 equal)
    assert_eq!(
        eliminate(
            &c,
            vec![
                sn(&c, &[(4, 4), (4, 5)], 1),
                sn(&c, &[(4, 4), (4, 3)], 1),
                sn(&c, &[(4, 4), (5, 4)], 1),
                sn(&c, &[(4, 4), (3, 4)], 1),
            ],
            &[]
        ),
        vec![false; 4]
    );
    // 4 snakes head 2 head, one longer
    assert_eq!(
        eliminate(
            &c,
            vec![
                sn(&c, &[(4, 4), (4, 5)], 1),
                sn(&c, &[(4, 4), (4, 3)], 1),
                sn(&c, &[(4, 4), (5, 4), (6, 4)], 1),
                sn(&c, &[(4, 4), (3, 4)], 1),
            ],
            &[]
        ),
        vec![false, false, true, false]
    );
}

#[test]
fn maybe_eliminate_snakes_priority() {
    // TestMaybeEliminateSnakesPriority. Snakes 1 and 2 have heads off-board in Go; here #0 is out
    // of health and #1 is flagged out of bounds. Snake #3 dies on the body of #2 even though #2
    // itself dies this turn (collisions are applied together).
    let c = ctx(10, 10, Mode::Standard);
    let alive = eliminate(
        &c,
        vec![
            sn(&c, &[(0, 0), (0, 0), (1, 0)], 0),
            sn(&c, &[(0, 0), (0, 0), (1, 0)], 1),
            sn(&c, &[(1, 0), (0, 0), (1, 0)], 1),
            sn(&c, &[(1, 0), (1, 1), (1, 2)], 1),
            sn(&c, &[(2, 2), (2, 1), (2, 0)], 1),
            sn(&c, &[(2, 2), (2, 3), (2, 4), (2, 5)], 1),
        ],
        &[1],
    );
    assert_eq!(alive, vec![false, false, false, false, false, true]);
}

#[test]
fn out_of_bounds_via_advance() {
    let c = ctx(11, 11, Mode::Standard);
    let mut s = st(vec![sn(&c, &[(0, 5), (1, 5), (2, 5)], 50), sn(&c, &[(5, 5), (5, 4), (5, 3)], 50)], vec![]);
    s.advance(&c, &[Left, Up]);
    assert!(!s.snakes[0].alive);
    assert!(s.snakes[1].alive);
}

/// Health after the starvation + hazard stage for a snake standing on a hazard cell.
/// Go's TestHazardDamagePerTurn calls the hazard stage alone, so we start 1 higher to absorb
/// our starvation step.
fn hazard_case(health: i32, dmg: i32, on_food: bool) -> (i32, bool) {
    let mut c = ctx(5, 5, Mode::Standard);
    c.hazard_damage = dmg;
    { let i = c.idx(0, 0) as usize; c.hazard[i] = 1; }
    let f = if on_food { pts(&c, &[(0, 0)]) } else { vec![] };
    let mut s = st(vec![sn(&c, &[(0, 0)], health + 1)], f);
    s.damage_stage(&c, &[false; 16]);
    let h = s.snakes[0].health;
    let mut dead = [false; 16];
    s.eliminate_stage(&mut dead);
    (h, s.snakes[0].alive)
}

#[test]
fn hazard_damage_per_turn() {
    // TestHazardDamagePerTurn: (health, damage, food) -> (health, eliminated)
    let cases = [
        (100, 1, false, 99, false),
        (100, 1, true, 100, false),
        (100, 99, false, 1, false),
        (100, 99, true, 100, false),
        (100, -1, false, 100, false),
        (99, -2, false, 100, false),
        (100, 100, false, 0, true),
        (100, 101, false, 0, true),
        (100, 999, false, 0, true),
        (100, 100, true, 100, false),
        (2, 1, false, 1, false),
        (1, 1, false, 0, true),
        (1, 999, false, 0, true),
        (0, 1, false, 0, true),
        (0, 999, false, 0, true),
    ];
    for (h0, dmg, f, h1, elim) in cases {
        let (h, alive) = hazard_case(h0, dmg, f);
        // On food the starvation point is still lost here (feeding then restores 100).
        let expect = if f { h0 } else { h1 };
        assert_eq!(h, expect, "health {h0} dmg {dmg} food {f}");
        assert_eq!(!alive, elim, "health {h0} dmg {dmg} food {f}");
    }
}

#[test]
fn maybe_damage_hazards() {
    // TestMaybeDamageHazards (damage 100): only the head cell matters.
    let mut c = ctx(10, 10, Mode::Standard);
    c.hazard_damage = 100;
    for &(x, y) in &[(1, 0), (2, 0), (3, 4), (3, 5), (3, 6)] {
        { let i = c.idx(x, y) as usize; c.hazard[i] = 1; }
    }
    let mut s = st(
        vec![sn(&c, &[(0, 0), (1, 0), (2, 0)], 101), sn(&c, &[(3, 3), (3, 4), (3, 5), (3, 6)], 101)],
        vec![],
    );
    s.damage_stage(&c, &[false; 16]);
    assert_eq!((s.snakes[0].health, s.snakes[1].health), (100, 100));
    { let i = c.idx(3, 3) as usize; c.hazard[i] = 1; }
    s.damage_stage(&c, &[false; 16]);
    assert_eq!((s.snakes[0].health, s.snakes[1].health), (99, 0));
}

#[test]
fn stacked_hazards_hurt_per_entry() {
    let mut c = ctx(11, 11, Mode::Standard);
    c.hazard_damage = 14;
    let h = c.idx(5, 6) as usize;
    c.hazard[h] = 2;
    let mut s = st(vec![sn(&c, &[(5, 5), (5, 4), (5, 3)], 100)], vec![]);
    s.advance(&c, &[Up]);
    assert_eq!(s.snakes[0].health, 100 - 1 - 28);
    // Food on a stacked hazard: no damage at all, and the snake eats.
    let mut s = st(vec![sn(&c, &[(5, 5), (5, 4), (5, 3)], 30)], pts(&c, &[(5, 6)]));
    s.advance(&c, &[Up]);
    assert_eq!(s.snakes[0].health, 100);
    assert_eq!(s.snakes[0].len(), 4);
}

#[test]
fn hazard_kills_before_eating_elsewhere_and_dead_snake_blocks_nobody() {
    // A snake killed by hazard damage does not block another snake's head this turn.
    let mut c = ctx(11, 11, Mode::Standard);
    c.hazard_damage = 14;
    { let i = c.idx(0, 6) as usize; c.hazard[i] = 1; }
    let mut s = st(
        vec![sn(&c, &[(0, 5), (0, 4), (0, 3)], 10), sn(&c, &[(1, 4), (2, 4), (3, 4)], 50)],
        vec![],
    );
    // Snake 1 moves into (0,4), which is snake 0's neck after the move. Snake 0 dies from the
    // hazard first, so snake 1 survives (Go: out-of-health snakes are skipped as "other").
    s.advance(&c, &[Up, Left]);
    assert!(!s.snakes[0].alive);
    assert!(s.snakes[1].alive);
}

#[test]
fn maybe_feed_snakes() {
    // TestMaybeFeedSnakes
    let c = ctx(10, 10, Mode::Standard);
    let no = [false; 16];
    // not on food
    let mut s = st(vec![sn(&c, &[(0, 0), (0, 1), (0, 2)], 5)], pts(&c, &[(3, 3)]));
    s.feed_stage(&no);
    assert_eq!((s.snakes[0].health, s.snakes[0].len(), s.food.len()), (5, 3, 1));
    // on food
    let mut s = st(vec![sn(&c, &[(2, 1), (1, 1), (1, 2), (2, 2)], 99)], pts(&c, &[(2, 1)]));
    s.feed_stage(&no);
    assert_eq!(body(&c, &s.snakes[0]), vec![(2, 1), (1, 1), (1, 2), (2, 2), (2, 2)]);
    assert_eq!(s.snakes[0].health, 100);
    assert!(s.food.is_empty());
    // food under body
    let mut s = st(vec![sn(&c, &[(0, 0), (0, 1), (0, 2)], 5)], pts(&c, &[(0, 1)]));
    s.feed_stage(&no);
    assert_eq!((s.snakes[0].len(), s.food.len()), (3, 1));
    // already eliminated
    let mut s = st(vec![Snake { body: pts(&c, &[(0, 0), (0, 1), (0, 2)]), health: 5, alive: false }], pts(&c, &[(0, 0)]));
    s.feed_stage(&no);
    assert_eq!((s.snakes[0].len(), s.food.len()), (3, 1));
    // multiple snakes on same food: both eat
    let mut s = st(
        vec![sn(&c, &[(0, 0), (0, 1), (0, 2)], 100), sn(&c, &[(0, 0), (1, 0), (2, 0)], 91)],
        pts(&c, &[(0, 0), (4, 4)]),
    );
    s.feed_stage(&no);
    assert_eq!(body(&c, &s.snakes[0]), vec![(0, 0), (0, 1), (0, 2), (0, 2)]);
    assert_eq!(body(&c, &s.snakes[1]), vec![(0, 0), (1, 0), (2, 0), (2, 0)]);
    assert_eq!(s.snakes[1].health, 100);
    assert_eq!(food(&c, &s), vec![(4, 4)]);
}

// ---------------------------------------------------------------- extra edge cases

#[test]
fn three_way_head_to_head() {
    let c = ctx(11, 11, Mode::Standard);
    // 5,5,4 meet at (5,5): all die.
    let mk = |l0: usize, l1: usize, l2: usize| {
        let a: Vec<(i32, i32)> = (0..l0 as i32).map(|k| (5, 4 - k)).collect();
        let b: Vec<(i32, i32)> = (0..l1 as i32).map(|k| (4, 5 + k)).collect();
        let d: Vec<(i32, i32)> = (0..l2 as i32).map(|k| (6, 5 + k)).collect();
        st(vec![sn(&c, &a, 90), sn(&c, &b, 90), sn(&c, &d, 90)], vec![])
    };
    let mut s = mk(5, 5, 4);
    s.advance(&c, &[Up, Right, Left]);
    assert_eq!(s.alive_count(), 0);
    // 6,5,5: the longest survives.
    let mut s = mk(5, 6, 5);
    s.advance(&c, &[Up, Right, Left]);
    assert_eq!(s.snakes.iter().map(|x| x.alive).collect::<Vec<_>>(), vec![false, true, false]);
    // Two equal longest + one short: everyone dies.
    let mut s = mk(3, 5, 5);
    s.advance(&c, &[Up, Right, Left]);
    assert_eq!(s.alive_count(), 0);
}

#[test]
fn two_snakes_eat_same_food_head_on_three_way() {
    // Three snakes reach one food together: all eat, food removed once, lengths decide.
    let c = ctx(11, 11, Mode::Standard);
    let mut s = st(
        vec![
            sn(&c, &[(5, 4), (5, 3), (5, 2)], 40),
            sn(&c, &[(4, 5), (3, 5), (2, 5), (1, 5)], 40),
            sn(&c, &[(6, 5), (7, 5), (8, 5)], 40),
        ],
        pts(&c, &[(5, 5), (0, 0)]),
    );
    s.advance(&c, &[Up, Right, Left]);
    assert_eq!(s.snakes.iter().map(|x| x.alive).collect::<Vec<_>>(), vec![false, true, false]);
    assert_eq!(s.snakes[1].len(), 5);
    assert_eq!(s.snakes[1].health, 100);
    assert_eq!(food(&c, &s), vec![(0, 0)]);
}

#[test]
fn moving_into_tails() {
    let c = ctx(11, 11, Mode::Standard);
    // Into another snake's tail: safe (the tail moves away).
    let mut s = st(vec![sn(&c, &[(3, 3), (3, 2), (3, 1)], 50), sn(&c, &[(5, 2), (4, 2), (4, 3)], 50)], vec![]);
    assert!(!s.cell_blocked_next(c.idx(4, 3)));
    s.advance(&c, &[Right, Right]); // snake 0 -> (4,3) = snake 1's tail
    assert!(s.snakes[0].alive && s.snakes[1].alive);

    // Into the tail of a snake that ate last turn (tail stacked): death.
    let mut s = st(
        vec![sn(&c, &[(3, 3), (3, 2), (3, 1)], 50), sn(&c, &[(5, 2), (4, 2), (4, 3), (4, 3)], 100)],
        vec![],
    );
    assert!(s.cell_blocked_next(c.idx(4, 3)));
    s.advance(&c, &[Right, Right]);
    assert!(!s.snakes[0].alive && s.snakes[1].alive);

    // Into the tail of a snake that eats THIS turn: safe (growth duplicates the new tail).
    let mut s = st(
        vec![sn(&c, &[(3, 3), (3, 2), (3, 1)], 50), sn(&c, &[(5, 2), (4, 2), (4, 3)], 50)],
        pts(&c, &[(6, 2)]),
    );
    s.advance(&c, &[Right, Right]);
    assert!(s.snakes[0].alive && s.snakes[1].alive);
    assert_eq!(body(&c, &s.snakes[1]), vec![(6, 2), (5, 2), (4, 2), (4, 2)]);

    // Own tail: safe; own stacked tail: death.
    let mut s = st(vec![sn(&c, &[(2, 2), (3, 2), (3, 3), (2, 3)], 50)], vec![]);
    s.advance(&c, &[Up]);
    assert!(s.snakes[0].alive);
    let mut s = st(vec![sn(&c, &[(2, 2), (3, 2), (3, 3), (2, 3), (2, 3)], 50)], vec![]);
    s.advance(&c, &[Up]);
    assert!(!s.snakes[0].alive);
}

#[test]
fn reversing_into_neck_is_death() {
    let c = ctx(11, 11, Mode::Standard);
    let mut s = st(vec![sn(&c, &[(5, 5), (5, 4), (5, 3)], 50)], vec![]);
    s.advance(&c, &[Down]);
    assert!(!s.snakes[0].alive);
    // Turn 0 stacked snake: every direction is fine.
    for d in [Up, Down, Left, Right] {
        let mut s = st(vec![sn(&c, &[(5, 5), (5, 5), (5, 5)], 100)], vec![]);
        s.advance(&c, &[d]);
        assert!(s.snakes[0].alive);
        assert_eq!(s.snakes[0].len(), 3);
    }
}

// ---------------------------------------------------------------- constrictor_test.go

#[test]
fn constrictor_move_and_collide_mad() {
    // constrictorMoveAndCollideMAD: food removed, both die.
    let c = ctx(10, 10, Mode::Constrictor);
    let mut s = st(
        vec![sn(&c, &[(1, 1), (2, 1)], 99), sn(&c, &[(1, 2), (2, 2)], 99)],
        pts(&c, &[(9, 9), (8, 8)]),
    );
    s.turn = 41;
    s.advance(&c, &[Up, Down]);
    assert!(!s.snakes[0].alive && !s.snakes[1].alive);
    assert!(s.food.is_empty());
}

#[test]
fn constrictor_growth_timing_matches_arena() {
    // Live arena constrictor game f780af7d (turns 0..3): length 3,3,4,5, health always 100.
    let c = ctx(11, 11, Mode::Constrictor);
    let mut s = st(vec![sn(&c, &[(1, 9), (1, 9), (1, 9)], 100), sn(&c, &[(9, 9), (9, 9), (9, 9)], 100)], vec![]);
    s.advance(&c, &[Down, Left]);
    assert_eq!(body(&c, &s.snakes[0]), vec![(1, 8), (1, 9), (1, 9)]);
    assert_eq!(s.snakes[1].len(), 3);
    s.advance(&c, &[Down, Left]);
    assert_eq!(body(&c, &s.snakes[0]), vec![(1, 7), (1, 8), (1, 9), (1, 9)]);
    s.advance(&c, &[Down, Down]);
    assert_eq!(body(&c, &s.snakes[0]), vec![(1, 6), (1, 7), (1, 8), (1, 9), (1, 9)]);
    assert_eq!(body(&c, &s.snakes[1]), vec![(7, 8), (7, 9), (8, 9), (9, 9), (9, 9)]);
    assert!(s.snakes.iter().all(|x| x.health == 100 && x.alive));
    // Tails never move again in constrictor: moving into one is death.
    assert!(s.cell_blocked_next(c.idx(9, 9)));
}

#[test]
fn constrictor_head_to_head_equal_both_die() {
    let c = ctx(11, 11, Mode::Constrictor);
    let mut s = st(
        vec![sn(&c, &[(4, 5), (3, 5), (2, 5), (2, 5)], 100), sn(&c, &[(6, 5), (7, 5), (8, 5), (8, 5)], 100)],
        vec![],
    );
    s.advance(&c, &[Right, Left]);
    assert_eq!(s.alive_count(), 0);
}

// ---------------------------------------------------------------- royale_test.go / maps/royale.go

fn hazard_set(c: &Ctx) -> Vec<(i32, i32)> {
    let mut v: Vec<(i32, i32)> = (0..c.cells() as u16).filter(|&i| c.hazard[i as usize] > 0).map(|i| c.xy(i)).collect();
    v.sort();
    v
}

#[test]
fn royale_hazards_schedule() {
    // TestRoyaleHazards (3x3, shrink every 10). The Go seed gives the side sequence
    // [minX+1, maxY-1, maxY-1, ...]; we feed the same sides and expect the same cells.
    let sides = [0u8, 3, 3, 2, 1, 0, 1, 2];
    let expect: [(i32, Vec<(i32, i32)>); 7] = [
        (1, vec![]),
        (9, vec![]),
        (10, vec![(0, 0), (0, 1), (0, 2)]),
        (11, vec![(0, 0), (0, 1), (0, 2)]),
        (19, vec![(0, 0), (0, 1), (0, 2)]),
        (20, vec![(0, 0), (0, 1), (0, 2), (1, 2), (2, 2)]),
        (31, vec![(0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 1), (2, 2)]),
    ];
    for (turn, cells) in expect {
        let mut c = ctx(3, 3, Mode::Royale);
        c.shrink_every = 10;
        royale_hazards(&mut c, turn, &sides);
        assert_eq!(hazard_set(&c), cells, "turn {turn}");
    }
    let mut c = ctx(3, 3, Mode::Royale);
    c.shrink_every = 10;
    royale_hazards(&mut c, 42, &sides);
    assert_eq!(hazard_set(&c).len(), 9);
}

#[test]
fn royale_hazards_arena_timing() {
    // Live arena royale game 09c51eb5: 0 hazards at turn 24, 11 at 25 and 49, 22 at 50.
    let sides = [3u8, 3, 0, 1];
    for (turn, n) in [(0, 0), (24, 0), (25, 11), (49, 11), (50, 22)] {
        let mut c = ctx(11, 11, Mode::Royale);
        c.shrink_every = 25;
        royale_hazards(&mut c, turn, &sides);
        assert_eq!(hazard_set(&c).len(), n, "turn {turn}");
    }
}

#[test]
fn royale_case_hazards_placed() {
    // royaleCaseHazardsPlaced: eating food that sits on a hazard costs nothing.
    let mut c = ctx(10, 10, Mode::Royale);
    c.hazard_damage = 1;
    for x in 0..10 {
        { let i = c.idx(x, 0) as usize; c.hazard[i] = 1; }
    }
    let mut s = st(
        vec![sn(&c, &[(1, 1), (1, 2)], 100), sn(&c, &[(3, 4), (3, 3)], 100), dead_sn()],
        pts(&c, &[(0, 0), (1, 0)]),
    );
    s.advance(&c, &[Down, Up, Left]);
    assert_eq!(body(&c, &s.snakes[0]), vec![(1, 0), (1, 1), (1, 1)]);
    assert_eq!(s.snakes[0].health, 100);
    assert_eq!(s.snakes[1].health, 99);
    assert_eq!(food(&c, &s), vec![(0, 0)]);
}

#[test]
fn shrink_ring_only_after_shrink_turn() {
    let mut c = ctx(11, 11, Mode::Royale);
    c.shrink_every = 25;
    c.hazard_damage = 14;
    c.set_shrink_ring(22, 4);
    assert_eq!(c.ring_turn, 25);
    assert_eq!(c.ring.iter().filter(|&&v| v > 0).count(), 40);
    let mut s = st(vec![sn(&c, &[(0, 5), (1, 5), (2, 5)], 100)], vec![]);
    s.turn = 23;
    s.advance(&c, &[Up]); // turn 23 -> 24: before the shrink, no ring damage
    assert_eq!(s.snakes[0].health, 99);
    s.advance(&c, &[Up]); // 24 -> 25: still uses turn-24 hazards
    assert_eq!(s.snakes[0].health, 98);
    s.advance(&c, &[Up]); // 25 -> 26: ring damage applies
    assert_eq!(s.snakes[0].health, 93);
}

// ---------------------------------------------------------------- board.go placement / food

#[test]
fn start_positions_and_food() {
    for n in 1..=8usize {
        for seed in 0..50u64 {
            let c = ctx(11, 11, Mode::Standard);
            let mut rng = Rng(seed * 2654435761 + 7);
            let s = setup(&c, n, &mut rng);
            let fixed = [(1, 1), (1, 9), (9, 1), (9, 9), (1, 5), (5, 1), (5, 9), (9, 5)];
            let mut heads = vec![];
            for sk in &s.snakes {
                assert_eq!(sk.len(), 3);
                assert!(sk.body.iter().all(|&b| b == sk.body[0]));
                assert_eq!(sk.health, 100);
                let h = c.xy(sk.head());
                assert!(fixed.contains(&h));
                assert!(!heads.contains(&h));
                heads.push(h);
            }
            // corners all used before cardinals or vice versa
            let corners = heads.iter().filter(|h| h.0 != 5 && h.1 != 5).count();
            assert!(corners == n.min(4) || corners == n.saturating_sub(4), "n {n} heads {heads:?}");
            // one food per snake (11x11 is not "small") + center
            let f = food(&c, &s);
            assert_eq!(f.len(), n + 1, "n {n}");
            assert_eq!(*f.last().unwrap(), (5, 5));
            for (k, &fd) in f[..n].iter().enumerate() {
                let h = heads[k];
                assert_eq!((fd.0 - h.0).abs(), 1);
                assert_eq!((fd.1 - h.1).abs(), 1);
                assert!(!((fd.0 == 0 || fd.0 == 10) && (fd.1 == 0 || fd.1 == 10)), "corner food");
            }
        }
    }
    // Constrictor ("empty" map): no food.
    let c = ctx(11, 11, Mode::Constrictor);
    let s = setup(&c, 4, &mut Rng(99));
    assert!(s.food.is_empty());
}

#[test]
fn spawned_food_never_next_to_a_head() {
    let c = ctx(11, 11, Mode::Standard);
    let mut rng = Rng(12345);
    let mut s = setup(&c, 4, &mut rng);
    s.food.clear();
    for _ in 0..300 {
        spawn_food(&c, &mut s, &mut rng, 1, 100);
    }
    for &f in &s.food {
        for sk in &s.snakes {
            assert!(c.dist(sk.head(), f) > 1);
            assert!(!sk.body.contains(&f));
        }
    }
    // minimum food top-up
    let mut s = setup(&c, 4, &mut rng);
    s.food.clear();
    spawn_food(&c, &mut s, &mut rng, 3, 0);
    assert_eq!(s.food.len(), 3);
}

// ---------------------------------------------------------------- property: safe_moves vs advance

#[test]
fn safe_moves_never_die_to_bodies() {
    // Random 4-snake playouts: whenever snake i picks a move from safe_moves and dies, the cause
    // must be a head-to-head (another head on the same cell) or health. A move outside
    // safe_moves (on-board) must always kill.
    let c = ctx(11, 11, Mode::Standard);
    let mut rng = Rng(777);
    let mut checked = 0;
    for g in 0..300 {
        let mut s = setup(&c, 4, &mut Rng(g * 31 + 1));
        for _ in 0..200 {
            if s.alive_count() < 2 {
                break;
            }
            let n = s.snakes.len();
            let mut moves = [Up; 16];
            let mut was_safe = [false; 16];
            for i in 0..n {
                if !s.snakes[i].alive {
                    continue;
                }
                let (ms, k) = s.safe_moves(&c, i);
                if k > 0 && rng.below(10) != 0 {
                    moves[i] = ms[rng.below(k)];
                    was_safe[i] = true;
                } else {
                    moves[i] = [Up, Down, Left, Right][rng.below(4)];
                    was_safe[i] = ms[..k].contains(&moves[i]);
                }
            }
            let before = s.clone();
            s.advance(&c, &moves[..n]);
            for i in 0..n {
                if !before.snakes[i].alive {
                    continue;
                }
                let nh = c.step(before.snakes[i].head(), moves[i]);
                if s.snakes[i].alive {
                    if !was_safe[i] {
                        // Only possible if the blocking body belonged to a snake that ran out of
                        // health or left the board this turn (those block nobody in the Go engine).
                        let excused = (0..n).any(|j| {
                            j != i
                                && before.snakes[j].alive
                                && !s.snakes[j].alive
                                && (s.snakes[j].health <= 0 || c.step(before.snakes[j].head(), moves[j]).is_none())
                        });
                        assert!(excused, "move into a blocked cell {:?} survived", nh.map(|h| c.xy(h)));
                    }
                    continue;
                }
                checked += 1;
                if was_safe[i] {
                    let h = s.snakes[i].head();
                    let h2h = (0..n).any(|j| j != i && before.snakes[j].alive && s.snakes[j].head() == h);
                    assert!(h2h || s.snakes[i].health <= 0, "safe move died to a body");
                }
            }
            spawn_food(&c, &mut s, &mut rng, 1, 15);
        }
    }
    assert!(checked > 100);
}

// ---------------------------------------------------------------- API mode detection

#[test]
fn from_api_detects_royale_by_map() {
    // Live arena Royale requests: ruleset "standard" + map "royale".
    let j = r#"{"game":{"id":"g","ruleset":{"name":"standard","version":"v1.0.0","settings":{"foodSpawnChance":15,"minimumFood":1,"hazardDamagePerTurn":14,"royale":{"shrinkEveryNTurns":25}}},"map":"royale","timeout":500},
      "turn":30,"board":{"height":11,"width":11,"food":[],"hazards":[{"x":0,"y":0},{"x":0,"y":1}],
      "snakes":[{"id":"a","health":90,"body":[{"x":5,"y":5},{"x":5,"y":4},{"x":5,"y":3}],"head":{"x":5,"y":5}}]},
      "you":{"id":"a","health":90,"body":[{"x":5,"y":5},{"x":5,"y":4},{"x":5,"y":3}],"head":{"x":5,"y":5}}}"#;
    let gs: snake::api::GameState = serde_json::from_str(j).unwrap();
    let (c, s) = State::from_api(&gs);
    assert_eq!(c.mode, Mode::Royale);
    assert_eq!(c.hazard_damage, 14);
    assert_eq!(c.shrink_every, 25);
    assert_eq!(c.hazard.iter().filter(|&&h| h > 0).count(), 2);
    assert_eq!(s.turn, 30);
    let j2 = j.replace("\"map\":\"royale\"", "\"map\":\"standard\"");
    let gs: snake::api::GameState = serde_json::from_str(&j2).unwrap();
    assert_eq!(State::from_api(&gs).0.mode, Mode::Standard);
}

#[test]
fn constrictor_walls_territory() {
    // With walls, a body that would have moved away in standard still blocks the BFS.
    use snake::eval::territory_opt;
    let c = ctx(5, 5, Mode::Constrictor);
    // Snake 0 at (0,1) boxed in by snake 1's body along x=1 (tail at (1,0)).
    let s = st(
        vec![sn(&c, &[(0, 1), (0, 0)], 100), sn(&c, &[(1, 4), (1, 3), (1, 2), (1, 1), (1, 0)], 100)],
        vec![],
    );
    let free = territory_opt(&c, &s, false);
    let walls = territory_opt(&c, &s, true);
    assert!(walls.area[0] < free.area[0]);
    assert_eq!(walls.area[0], 2); // head (0,1) + (0,2); the longer snake 1 wins (0,3),(0,4)
}
