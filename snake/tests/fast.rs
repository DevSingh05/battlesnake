//! Checks for the search fast paths: advance_undo/undo must restore the exact state, and the
//! bitboard territory must match the reference BFS.

use snake::board::{Ctx, Dir, Mode, State, DIRS};
use snake::eval::{territory_bb, territory_scalar};
use snake::sim::{royale_hazards, setup, spawn_food, Rng};

fn random_ctx(rng: &mut Rng, mode: Mode, size: i32) -> Ctx {
    let mut c = Ctx::new(size, size, mode);
    if mode == Mode::Royale {
        c.hazard_damage = [14, 14, 30, 1, 100, -5][rng.below(6)];
        c.shrink_every = [5, 10, 25][rng.below(3)];
    }
    c
}

fn pick_moves(st: &State, ctx: &Ctx, rng: &mut Rng) -> Vec<Dir> {
    (0..st.snakes.len())
        .map(|i| {
            let (ms, k) = st.safe_moves(ctx, i);
            if k > 0 && rng.below(10) != 0 {
                ms[rng.below(k)]
            } else {
                DIRS[rng.below(4)]
            }
        })
        .collect()
}

fn same_state(a: &State, b: &State) -> bool {
    a.turn == b.turn
        && a.food == b.food
        && a.snakes.len() == b.snakes.len()
        && a.snakes.iter().zip(b.snakes.iter()).all(|(x, y)| x.alive == y.alive && x.health == y.health && x.body == y.body)
}

fn play<F: FnMut(&Ctx, &State)>(seed: u64, steps: usize, mut f: F, mut g: impl FnMut(&Ctx, &mut State, &[Dir])) {
    let mut rng = Rng(seed);
    let mut done = 0;
    while done < steps {
        let mode = [Mode::Standard, Mode::Royale, Mode::Constrictor][rng.below(3)];
        let size = [11, 11, 11, 7, 19][rng.below(5)];
        let n = [1, 2, 2, 3, 4, 4, 4, 8][rng.below(8)];
        let mut ctx = random_ctx(&mut rng, mode, size);
        let sides: Vec<u8> = (0..64).map(|_| rng.below(4) as u8).collect();
        let mut st = setup(&ctx, n, &mut rng);
        while st.alive_count() >= 1 && st.turn < 300 && done < steps {
            let mut pc = ctx.clone();
            if ctx.shrink_every > 0 {
                pc.set_shrink_ring(st.turn, 4);
            }
            pc.prepare();
            f(&pc, &st);
            let moves = pick_moves(&st, &ctx, &mut rng);
            g(&ctx, &mut st, &moves);
            done += 1;
            spawn_food(&ctx, &mut st, &mut rng, 1, 25);
            royale_hazards(&mut ctx, st.turn, &sides);
        }
    }
}

#[test]
fn undo_restores_state() {
    play(
        0x1234_5678_9abc_def1,
        100_000,
        |_, _| {},
        |ctx, st, moves| {
            let snap = st.clone();
            let u = st.advance_undo(ctx, moves);
            let mut plain = snap.clone();
            plain.advance(ctx, moves);
            assert!(same_state(st, &plain), "advance_undo must equal advance");
            st.undo(&u);
            assert!(same_state(st, &snap), "undo must restore the state");
            st.advance(ctx, moves);
        },
    );
}

#[test]
fn bitboard_territory_matches_scalar() {
    let (mut total, mut mismatch, mut exact) = (0, 0, 0);
    play(
        0xfeed_beef_1234_5677,
        60_000,
        |ctx, st| {
            if !ctx.bitboard_ok() {
                return;
            }
            for (walls, fc) in [(false, None), (true, None), (false, Some(3)), (false, Some(0)), (true, Some(5))] {
                let a = territory_bb(ctx, st, walls, fc);
                let b = territory_scalar(ctx, st, walls, fc.map(|p| (p, false)));
                let eq = a.area == b.area
                    && a.food_dist == b.food_dist
                    && a.hazard_area == b.hazard_area
                    && a.ring_area == b.ring_area
                    && a.food_owned == b.food_owned
                    && a.area_even == b.area_even
                    && a.tails_owned == b.tails_owned
                    && a.food_d0 == b.food_d0;
                total += 1;
                if st.alive_count() <= 2 {
                    exact += 1;
                    assert!(eq, "territory mismatch with <= 2 snakes (walls={walls})");
                } else if !eq {
                    mismatch += 1;
                }
            }
        },
        |ctx, st, moves| st.advance(ctx, moves),
    );
    assert!(exact > 10_000);
    assert!(mismatch * 50 < total, "too many 3-way tie mismatches: {mismatch}/{total}");
}
