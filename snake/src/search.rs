//! Paranoid alpha-beta over simultaneous moves with iterative deepening.
//!
//! Each ply: we pick a move (max), then the nearby opponents pick a joint move (min),
//! and the turn resolves simultaneously with the exact rules. Far-away opponents play
//! a cheap default move. Deepens until the time budget runs out.

use crate::board::{Ctx, Dir, State, DIRS};
use crate::eval::{evaluate, LOSS, WIN};
use crate::params::Params;
use std::time::Instant;

pub struct SearchResult {
    pub best: Dir,
    pub score: i32,
    pub depth: u32,
    pub nodes: u64,
    pub root_scores: Vec<(Dir, i32)>,
}

struct Searcher<'a> {
    ctx: &'a Ctx,
    p: &'a Params,
    deadline: Instant,
    nodes: u64,
    aborted: bool,
}

impl<'a> Searcher<'a> {
    #[inline]
    fn out_of_time(&mut self) -> bool {
        if self.aborted {
            return true;
        }
        if self.nodes & 255 == 0 && Instant::now() >= self.deadline {
            self.aborted = true;
        }
        self.aborted
    }

    /// Cheap default move for an unsearched opponent: the safe move with the most
    /// onward safe moves (keeps going straight on ties).
    fn default_move(&self, st: &State, i: usize) -> Dir {
        let (moves, k) = st.safe_moves(self.ctx, i);
        if k == 0 {
            return st.snakes[i].facing(self.ctx).unwrap_or(Dir::Up);
        }
        let facing = st.snakes[i].facing(self.ctx);
        let mut best = moves[0];
        let mut best_v = -1;
        for &d in &moves[..k] {
            let nh = self.ctx.step(st.snakes[i].head(), d).unwrap();
            let mut v = 0;
            for d2 in DIRS {
                if let Some(c) = self.ctx.step(nh, d2) {
                    if !st.cell_blocked_next(c) {
                        v += 2;
                    }
                }
            }
            if Some(d) == facing {
                v += 1;
            }
            if v > best_v {
                best_v = v;
                best = d;
            }
        }
        best
    }

    /// Indices of opponents searched exactly at this node (closest first).
    fn relevant(&self, st: &State) -> ([usize; 16], usize) {
        let me = st.snakes[0].head();
        let mut v: [(i32, usize); 16] = [(0, 0); 16];
        let mut k = 0;
        for (i, s) in st.snakes.iter().enumerate().skip(1) {
            if s.alive {
                let d = self.ctx.dist(me, s.head());
                if d <= self.p.opp_radius {
                    v[k] = (d, i);
                    k += 1;
                }
            }
        }
        v[..k].sort_unstable();
        let k = k.min(self.p.max_opp_search);
        let mut out = [0usize; 16];
        for j in 0..k {
            out[j] = v[j].1;
        }
        (out, k)
    }

    fn max_node(&mut self, st: &State, depth: u32, ply: i32, mut alpha: i32, beta: i32) -> i32 {
        self.nodes += 1;
        if !st.snakes[0].alive {
            // Duel: both snakes out on the same turn is a draw, optionally scored above a loss.
            if self.p.duel_draw != 0 && st.snakes.len() == 2 && !st.snakes[1].alive {
                return self.p.duel_draw_score;
            }
            return LOSS + ply;
        }
        if st.snakes.len() > 1 && st.snakes[1..].iter().all(|s| !s.alive) {
            return WIN - ply;
        }
        if depth == 0 || self.out_of_time() {
            return evaluate(self.ctx, st, self.p);
        }
        let (mut my_moves, mut mk) = st.safe_moves(self.ctx, 0);
        if mk == 0 {
            // Every move is fatal unless a tail/body moves unexpectedly; still pick one.
            my_moves = DIRS;
            mk = 4;
        }
        let mut best = i32::MIN;
        for &m in &my_moves[..mk] {
            let v = self.min_node(st, m, depth, ply, alpha, beta);
            if self.aborted {
                return best.max(v);
            }
            if v > best {
                best = v;
            }
            if best > alpha {
                alpha = best;
            }
            if alpha >= beta {
                break;
            }
        }
        best
    }

    fn min_node(&mut self, st: &State, my: Dir, depth: u32, ply: i32, alpha: i32, mut beta: i32) -> i32 {
        let n = st.snakes.len();
        let mut base = [Dir::Up; 16];
        base[0] = my;
        for i in 1..n {
            if st.snakes[i].alive {
                base[i] = self.default_move(st, i);
            }
        }
        let (rel, rk) = self.relevant(st);
        // Candidate moves for each relevant opponent.
        let mut cand: [[Dir; 4]; 16] = [[Dir::Up; 4]; 16];
        let mut ck = [1usize; 16];
        for j in 0..rk {
            let i = rel[j];
            let (ms, k) = st.safe_moves(self.ctx, i);
            if k == 0 {
                cand[j][0] = base[i];
                ck[j] = 1;
            } else {
                cand[j] = ms;
                ck[j] = k;
            }
        }
        // Enumerate the joint opponent moves (odometer).
        let mut idx = [0usize; 16];
        let mut best = i32::MAX;
        loop {
            let mut moves = base;
            for j in 0..rk {
                moves[rel[j]] = cand[j][idx[j]];
            }
            let mut child = st.clone();
            child.advance(self.ctx, &moves[..n]);
            // Eat-early bonus: reward eating sooner rather than at the horizon.
            let bonus = if self.p.eat_bonus != 0
                && self.ctx.mode != crate::board::Mode::Constrictor
                && child.snakes[0].alive
                && child.snakes[0].len() > st.snakes[0].len()
            {
                let mut b = self.p.eat_bonus as f64;
                for _ in 0..ply {
                    b *= self.p.eat_decay_pct as f64 / 100.0;
                }
                b as i32
            } else {
                0
            };
            let v = if bonus == 0 {
                self.max_node(&child, depth - 1, ply + 1, alpha, beta)
            } else {
                self.max_node(&child, depth - 1, ply + 1, alpha.saturating_sub(bonus), beta.saturating_sub(bonus))
                    .saturating_add(bonus)
            };
            if v < best {
                best = v;
            }
            if self.aborted {
                return best;
            }
            if best < beta {
                beta = best;
            }
            if alpha >= beta {
                break;
            }
            // advance odometer
            let mut j = 0;
            loop {
                if j == rk {
                    return best;
                }
                idx[j] += 1;
                if idx[j] < ck[j] {
                    break;
                }
                idx[j] = 0;
                j += 1;
            }
        }
        best
    }
}

pub fn choose_move(ctx: &Ctx, st: &State, p: &Params, deadline: Instant) -> SearchResult {
    // Per-game adjustments (all off by default).
    let ring_ctx;
    let ctx = if (p.ring_damage != 0 || p.w_ring_area != 0) && ctx.shrink_every > 0 {
        let mut c = ctx.clone();
        c.set_shrink_ring(st.turn, p.ring_damage);
        ring_ctx = c;
        &ring_ctx
    } else {
        ctx
    };
    let duel_p;
    let p = match p.for_game(ctx.mode, st.alive_count()) {
        Some(q) => {
            duel_p = q;
            &duel_p
        }
        None => p,
    };
    let mut s = Searcher { ctx, p, deadline, nodes: 0, aborted: false };
    let (safe, sk) = st.safe_moves(ctx, 0);
    let mut root: Vec<Dir> = if sk > 0 { safe[..sk].to_vec() } else { DIRS.to_vec() };
    let mut result = SearchResult {
        best: root[0],
        score: i32::MIN,
        depth: 0,
        nodes: 0,
        root_scores: vec![],
    };
    if root.len() == 1 {
        result.best = root[0];
        result.root_scores = vec![(root[0], 0)];
        return result;
    }
    let mut depth = 1;
    while depth <= p.max_depth {
        let mut scores: Vec<(Dir, i32)> = Vec::with_capacity(root.len());
        let mut alpha = i32::MIN + 1;
        for &m in &root {
            let v = s.min_node(st, m, depth, 0, alpha - 1, i32::MAX);
            if s.aborted {
                break;
            }
            scores.push((m, v));
            if v > alpha {
                alpha = v;
            }
        }
        if s.aborted {
            break;
        }
        // Stable sort: best first (keeps previous order on ties).
        scores.sort_by(|a, b| b.1.cmp(&a.1));
        result.best = scores[0].0;
        result.score = scores[0].1;
        result.depth = depth;
        root = scores.iter().map(|x| x.0).collect();
        result.root_scores = scores;
        // Proven win/loss: deeper search can't change the decision.
        if result.score >= WIN - 1000 || (result.root_scores.iter().all(|x| x.1 <= LOSS + 1000)) {
            if result.score >= WIN - 1000 {
                break;
            }
        }
        depth += 1;
    }
    result.nodes = s.nodes;
    // Constrictor: among root moves within con_root_center of the best score, take the one that
    // ends closest to the centre (paranoid search tends to break near-ties toward the edge).
    if p.con_root_center > 0 && ctx.mode == crate::board::Mode::Constrictor && result.root_scores.len() > 1 {
        let best = result.root_scores[0].1;
        if best > crate::eval::LOSS + 1000 {
            let head = st.snakes[0].head();
            let cd = |d: Dir| -> i32 {
                let c = ctx.step(head, d).unwrap_or(head);
                let (x, y) = ctx.xy(c);
                (2 * x - (ctx.w - 1)).abs() + (2 * y - (ctx.h - 1)).abs()
            };
            let mut pick = result.best;
            let mut pick_d = cd(pick);
            for &(d, v) in &result.root_scores {
                if v >= best - p.con_root_center && cd(d) < pick_d {
                    pick = d;
                    pick_d = cd(d);
                }
            }
            result.best = pick;
        }
    }
    result
}
