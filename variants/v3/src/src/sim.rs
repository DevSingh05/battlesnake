//! Game simulation pieces outside the per-turn rules: start placement, food spawning and the
//! Royale shrink schedule (ports of rules/board.go, maps/standard.go, maps/royale.go).
//! Used by the local arena (bin/arena.rs) and the rule tests.

use crate::board::{Ctx, Mode, Snake, State};

pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}

pub fn setup(ctx: &Ctx, n: usize, rng: &mut Rng) -> State {
    let w = ctx.w;
    let (mn, md, mx) = (1, (w - 1) / 2, w - 2);
    let mut corners = vec![(mn, mn), (mn, mx), (mx, mn), (mx, mx)];
    let mut cards = vec![(mn, md), (md, mn), (md, mx), (mx, md)];
    rng.shuffle(&mut corners);
    rng.shuffle(&mut cards);
    let starts: Vec<(i32, i32)> = if rng.below(2) == 0 {
        corners.iter().chain(cards.iter()).copied().collect()
    } else {
        cards.iter().chain(corners.iter()).copied().collect()
    };
    let mut snakes = Vec::new();
    for i in 0..n {
        let c = ctx.idx(starts[i].0, starts[i].1);
        snakes.push(Snake { body: vec![c, c, c], health: 100, alive: true });
    }
    let mut food: Vec<u16> = Vec::new();
    let center = ((w - 1) / 2, (ctx.h - 1) / 2);
    // Constrictor on the arena uses the "empty" map: no food at all.
    if ctx.mode != Mode::Constrictor {
        let small = ctx.w * ctx.h < 11 * 11;
        if n <= 4 || !small {
            for s in &snakes {
                let (hx, hy) = ctx.xy(s.body[0]);
                let mut opts = vec![];
                for (px, py) in [(hx - 1, hy - 1), (hx - 1, hy + 1), (hx + 1, hy - 1), (hx + 1, hy + 1)] {
                    if (px, py) == center || food.contains(&ctx.idx(px, py)) {
                        continue;
                    }
                    let away = (px < hx && hx < center.0) || (center.0 < hx && hx < px) || (py < hy && hy < center.1) || (center.1 < hy && hy < py);
                    if !away {
                        continue;
                    }
                    if (px == 0 || px == w - 1) && (py == 0 || py == ctx.h - 1) {
                        continue;
                    }
                    opts.push(ctx.idx(px, py));
                }
                if !opts.is_empty() {
                    food.push(opts[rng.below(opts.len())]);
                }
            }
        }
        food.push(ctx.idx(center.0, center.1));
    }
    State { turn: 0, snakes, food }
}

pub fn spawn_food(ctx: &Ctx, st: &mut State, rng: &mut Rng, min_food: usize, chance: usize) {
    if ctx.mode == Mode::Constrictor {
        return;
    }
    let need = if st.food.len() < min_food {
        min_food - st.food.len()
    } else if chance > 0 && (100 - rng.below(100)) < chance {
        1
    } else {
        0
    };
    if need == 0 {
        return;
    }
    // rules.GetUnoccupiedPoints(b, false, false): no food, no body, and not next to any head.
    let mut free: Vec<u16> = (0..ctx.cells() as u16)
        .filter(|&c| {
            !st.food.contains(&c)
                && !st.snakes.iter().any(|s| {
                    s.alive && (s.body.contains(&c) || ctx.dist(s.head(), c) == 1)
                })
        })
        .collect();
    rng.shuffle(&mut free);
    for c in free.into_iter().take(need) {
        st.food.push(c);
    }
}

/// Returns the placement (1 = winner) of each seat.
/// Royale map (maps/royale.go): hazards at turn T = everything outside the rectangle left after
/// floor(T / N) shrinks, each shrink taking one side picked from a per-game random sequence.
pub fn royale_hazards(ctx: &mut Ctx, turn: i32, sides: &[u8]) {
    let n = ctx.shrink_every;
    if n <= 0 || turn < n {
        return;
    }
    let (mut x0, mut x1, mut y0, mut y1) = (0, ctx.w - 1, 0, ctx.h - 1);
    for k in 0..(turn / n) as usize {
        match sides[k % sides.len()] {
            0 => x0 += 1,
            1 => x1 -= 1,
            2 => y0 += 1,
            _ => y1 -= 1,
        }
    }
    for y in 0..ctx.h {
        for x in 0..ctx.w {
            let i = ctx.idx(x, y) as usize;
            ctx.hazard[i] = (x < x0 || x > x1 || y < y0 || y > y1) as u8;
        }
    }
}

