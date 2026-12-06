//! Paranoid alpha-beta over simultaneous moves with iterative deepening.
//!
//! Each ply: we pick a move (max), then the nearby opponents pick a joint move (min),
//! and the turn resolves simultaneously with the exact rules. Far-away opponents play
//! a cheap default move. Deepens until the time budget runs out.
//!
//! The tree is walked on one mutable State (advance_undo / undo), so nodes allocate nothing.
//! Optional (params.rs): move ordering (killers + history), focus search, horizon
//! extensions, a smarter default move, and use of interrupted iterations.

use crate::board::{Ctx, Dir, State, DIRS, MAX_SNAKES, NONE};
use crate::eval::{evaluate, LOSS, WIN};
use crate::params::Params;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Instant;

pub struct SearchResult {
    pub best: Dir,
    pub score: i32,
    pub depth: u32,
    pub nodes: u64,
    pub root_scores: Vec<(Dir, i32)>,
}

const MAX_PLY: usize = 96;

/// Cells blocked next turn for one node: a bitboard when the board fits, else the slow scan.
struct Blk(u128, bool);
const NO_MOVE: u8 = 255;

struct Searcher<'a> {
    ctx: &'a Ctx,
    p: &'a Params,
    deadline: Instant,
    nodes: u64,
    aborted: bool,
    /// Focus opponent for the current sub-search (focus search), if any.
    focus: Option<usize>,
    killer_me: [u8; MAX_PLY],
    /// Joint opponent move that last caused a cutoff at this ply (per snake index).
    killer_opp: [[u8; MAX_SNAKES]; MAX_PLY],
    /// History counters, indexed [snake * cells + head cell][dir].
    hist: Vec<[u32; 4]>,
    /// Parallel root search: best root value found so far at this depth by any thread.
    shared_alpha: Option<&'a AtomicI32>,
}

impl<'a> Searcher<'a> {
    fn new(ctx: &'a Ctx, p: &'a Params, deadline: Instant, n: usize) -> Self {
        Searcher {
            ctx,
            p,
            deadline,
            nodes: 0,
            aborted: false,
            focus: None,
            killer_me: [NO_MOVE; MAX_PLY],
            killer_opp: [[NO_MOVE; MAX_SNAKES]; MAX_PLY],
            hist: if p.order != 0 { vec![[0; 4]; n * ctx.cells()] } else { Vec::new() },
            shared_alpha: None,
        }
    }

    #[inline]
    fn out_of_time(&mut self) -> bool {
        if self.aborted {
            return true;
        }
        if self.nodes & 63 == 0 && Instant::now() >= self.deadline {
            self.aborted = true;
        }
        self.aborted
    }

    #[inline]
    fn blk(&self, st: &State) -> Blk {
        if self.ctx.bitboard_ok() {
            Blk(st.blocked_next_bb(), true)
        } else {
            Blk(0, false)
        }
    }

    #[inline]
    fn blocked(&self, st: &State, b: &Blk, c: u16) -> bool {
        if b.1 {
            (b.0 >> c) & 1 != 0
        } else {
            st.cell_blocked_next(c)
        }
    }

    /// Same as State::safe_moves, using the node's blocked set.
    #[inline]
    fn safe(&self, st: &State, b: &Blk, i: usize) -> ([Dir; 4], usize) {
        let mut out = [Dir::Up; 4];
        let mut k = 0;
        let s = &st.snakes[i];
        if !s.alive {
            return (out, 0);
        }
        let nb = &self.ctx.nb[s.body[0] as usize];
        for d in DIRS {
            let x = nb[d.idx()];
            if x != NONE && !self.blocked(st, b, x) {
                out[k] = d;
                k += 1;
            }
        }
        (out, k)
    }

    /// Number of safe onward moves from cell c (after everyone moves once).
    #[inline]
    fn onward(&self, st: &State, b: &Blk, c: u16) -> i32 {
        let nb = &self.ctx.nb[c as usize];
        let mut v = 0;
        for d in 0..4 {
            let x = nb[d];
            if x != NONE && !self.blocked(st, b, x) {
                v += 1;
            }
        }
        v
    }

    /// Cheap default move for an unsearched opponent: the safe move with the most
    /// onward safe moves (keeps going straight on ties).
    fn default_move(&self, st: &State, b: &Blk, i: usize) -> Dir {
        if self.p.smart_default != 0 {
            return self.smart_move(st, b, i);
        }
        let (moves, k) = self.safe(st, b, i);
        let facing = st.snakes[i].facing(self.ctx);
        if k == 0 {
            return facing.unwrap_or(Dir::Up);
        }
        let head = st.snakes[i].head() as usize;
        let mut best = moves[0];
        let mut best_v = -1;
        for &d in &moves[..k] {
            let nh = self.ctx.nb[head][d.idx()];
            let mut v = 2 * self.onward(st, b, nh);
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

    /// Smarter default move: onward space, avoid cells an equal-or-longer head can also
    /// reach, pull toward food when hungry or not the longest, slight centre pull.
    fn smart_move(&self, st: &State, b: &Blk, i: usize) -> Dir {
        let (moves, k) = self.safe(st, b, i);
        let me = &st.snakes[i];
        let facing = me.facing(self.ctx);
        if k == 0 {
            return facing.unwrap_or(Dir::Up);
        }
        let ctx = self.ctx;
        let head = me.head() as usize;
        let my_len = me.len();
        let mut longest_other = 0;
        for (j, s) in st.snakes.iter().enumerate() {
            if j != i && s.alive {
                longest_other = longest_other.max(s.len());
            }
        }
        let hungry = me.health < 35 || my_len <= longest_other;
        let (cx, cy) = (ctx.w / 2, ctx.h / 2);
        let mut best = moves[0];
        let mut best_v = i32::MIN;
        for &d in &moves[..k] {
            let nh = ctx.nb[head][d.idx()];
            let mut v = 20 * self.onward(st, b, nh);
            for (j, s) in st.snakes.iter().enumerate() {
                if j != i && s.alive && s.len() >= my_len && ctx.dist(s.head(), nh) == 1 {
                    v -= 60;
                }
            }
            if hungry && !st.food.is_empty() {
                let fd = st.food.iter().map(|&f| ctx.dist(f, nh)).min().unwrap();
                v -= 4 * fd;
            }
            let (x, y) = ctx.xy(nh);
            v -= (x - cx).abs() + (y - cy).abs();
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

    /// Opponents searched exactly at this node (closest first).
    fn free_opponents(&self, st: &State, ply: i32) -> ([usize; 16], usize) {
        let me = st.snakes[0].head();
        let mut out = [0usize; 16];
        if let (Some(f), true) = (self.focus, ply > 0) {
            // Focus search below the first reply: the focus opponent plus any opponent
            // whose head is close to ours.
            let mut v: [(i32, usize); 16] = [(0, 0); 16];
            let mut k = 0;
            for (i, s) in st.snakes.iter().enumerate().skip(1) {
                if s.alive {
                    let d = self.ctx.dist(me, s.head());
                    if i == f || d <= self.p.focus_reach {
                        v[k] = (if i == f { -1 } else { d }, i);
                        k += 1;
                    }
                }
            }
            v[..k].sort_unstable();
            for j in 0..k {
                out[j] = v[j].1;
            }
            return (out, k);
        }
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
        for j in 0..k {
            out[j] = v[j].1;
        }
        (out, k)
    }

    #[inline]
    fn threat(&self, st: &State) -> bool {
        let me = st.snakes[0].head();
        st.snakes[1..].iter().any(|s| s.alive && self.ctx.dist(me, s.head()) <= self.p.ext_dist)
    }

    fn max_node(&mut self, st: &mut State, mut depth: u32, ply: i32, mut alpha: i32, beta: i32, mut ext: u32) -> i32 {
        self.nodes += 1;
        // Clock check every 64 nodes, leaves included, so we stop promptly.
        let stop = self.out_of_time();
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
        if depth == 0 {
            if ext > 0 && (ply as usize) < MAX_PLY - 1 && self.threat(st) {
                depth = 1;
                ext -= 1;
            } else {
                return evaluate(self.ctx, st, self.p);
            }
        }
        if stop {
            return evaluate(self.ctx, st, self.p);
        }
        let blk = self.blk(st);
        let (mut my_moves, mut mk) = self.safe(st, &blk, 0);
        if mk == 0 {
            // Every move is fatal unless a tail/body moves unexpectedly; still pick one.
            my_moves = DIRS;
            mk = 4;
        }
        if mk == 1 && self.p.ext_forced != 0 && ext > 0 && (ply as usize) < MAX_PLY - 1 {
            // Forced move: don't count this ply.
            depth += 1;
            ext -= 1;
        }
        let ordering = self.p.order != 0;
        let pu = ply as usize;
        if ordering && mk > 1 {
            let km = self.killer_me[pu];
            if km != NO_MOVE {
                if let Some(pos) = my_moves[..mk].iter().position(|d| d.idx() as u8 == km) {
                    my_moves[..=pos].rotate_right(1);
                }
            }
        }
        let mut best = i32::MIN;
        let mut best_m = my_moves[0];
        for &m in &my_moves[..mk] {
            let v = self.min_node(st, &blk, m, depth, ply, alpha, beta, ext);
            if self.aborted {
                return best.max(v);
            }
            if v > best {
                best = v;
                best_m = m;
            }
            if best > alpha {
                alpha = best;
            }
            if alpha >= beta {
                break;
            }
        }
        if ordering {
            self.killer_me[pu] = best_m.idx() as u8;
        }
        best
    }

    fn min_node(&mut self, st: &mut State, blk: &Blk, my: Dir, depth: u32, ply: i32, mut alpha: i32, mut beta: i32, ext: u32) -> i32 {
        let n = st.snakes.len();
        let (rel, rk) = self.free_opponents(st, ply);
        let mut base = [Dir::Up; 16];
        base[0] = my;
        for i in 1..n {
            if st.snakes[i].alive && (!rel[..rk].contains(&i) || self.safe(st, blk, i).1 == 0) {
                base[i] = self.default_move(st, blk, i);
            }
        }
        let ordering = self.p.order != 0;
        let pu = ply as usize;
        let cells = self.ctx.cells();
        // Candidate moves for each free opponent.
        let mut cand: [[Dir; 4]; 16] = [[Dir::Up; 4]; 16];
        let mut ck = [1usize; 16];
        for j in 0..rk {
            let i = rel[j];
            let (mut ms, k) = self.safe(st, blk, i);
            if k == 0 {
                cand[j][0] = base[i];
                ck[j] = 1;
                continue;
            }
            if ordering && k > 1 {
                let km = self.killer_opp[pu][i];
                let h = &self.hist[i * cells + st.snakes[i].head() as usize];
                let mut keys = [0u64; 4];
                for t in 0..k {
                    let d = ms[t].idx();
                    keys[t] = ((d as u8 == km) as u64) << 40 | (h[d] as u64);
                }
                // insertion sort, descending by key (stable)
                for a in 1..k {
                    let mut b = a;
                    while b > 0 && keys[b] > keys[b - 1] {
                        keys.swap(b, b - 1);
                        ms.swap(b, b - 1);
                        b -= 1;
                    }
                }
            }
            cand[j] = ms;
            ck[j] = k;
        }
        // Enumerate the joint opponent moves (odometer).
        // OPP_NO_SUICIDE: below the root reply, skip joint moves where a free opponent with another
        // option dies this turn (real opponents do not trade themselves to take us out). If every
        // joint move is like that, enumerate again without the filter.
        let mut filter = self.p.opp_no_suicide != 0 && ply >= 1 && rk > 0;
        let mut best = i32::MAX;
        loop {
        let mut idx = [0usize; 16];
        'e: loop {
            let mut moves = base;
            for j in 0..rk {
                moves[rel[j]] = cand[j][idx[j]];
            }
            if ply == 0 {
                // Parallel root: pick up a better bound found by another root move's thread.
                if let Some(sa) = self.shared_alpha {
                    let a = sa.load(Ordering::Relaxed);
                    if a > i32::MIN + 1 && a - 1 > alpha {
                        alpha = a - 1;
                        if alpha >= beta {
                            return best.min(beta);
                        }
                    }
                }
            }
            let my_len = st.snakes[0].body.len();
            let u = st.advance_undo(self.ctx, &moves[..n]);
            if filter && (0..rk).any(|j| ck[j] > 1 && !st.snakes[rel[j]].alive) {
                st.undo(&u);
            } else {
            // Eat-early bonus: reward eating sooner rather than at the horizon.
            let bonus = if self.p.eat_bonus != 0
                && self.ctx.mode != crate::board::Mode::Constrictor
                && st.snakes[0].alive
                && st.snakes[0].body.len() > my_len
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
                self.max_node(st, depth - 1, ply + 1, alpha, beta, ext)
            } else {
                self.max_node(st, depth - 1, ply + 1, alpha.saturating_sub(bonus), beta.saturating_sub(bonus), ext)
                    .saturating_add(bonus)
            };
            st.undo(&u);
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
                if ordering {
                    let bonus = depth * depth;
                    for j in 0..rk {
                        let i = rel[j];
                        let d = moves[i].idx();
                        self.killer_opp[pu][i] = d as u8;
                        let h = &mut self.hist[i * cells + st.snakes[i].head() as usize];
                        h[d] = h[d].saturating_add(bonus);
                    }
                }
                break;
            }
            }
            // advance odometer
            let mut j = 0;
            loop {
                if j == rk {
                    break 'e;
                }
                idx[j] += 1;
                if idx[j] < ck[j] {
                    break;
                }
                idx[j] = 0;
                j += 1;
            }
        }
        if best == i32::MAX && filter && !self.aborted {
            filter = false;
            continue;
        }
        return best;
        }
    }

    /// Value of root move m: min over the focus sub-searches (or one plain search).
    fn root_value(&mut self, st: &mut State, m: Dir, depth: u32, alpha: i32, focus: &mut [usize]) -> i32 {
        if focus.is_empty() {
            self.focus = None;
            let blk = self.blk(st);
            return self.min_node(st, &blk, m, depth, 0, alpha, i32::MAX, self.p.ext);
        }
        let mut v = i32::MAX;
        for k in 0..focus.len() {
            self.focus = Some(focus[k]);
            let blk = self.blk(st);
            let x = self.min_node(st, &blk, m, depth, 0, alpha, v, self.p.ext);
            if self.aborted {
                return v.min(x);
            }
            if x < v {
                v = x;
            }
            if v <= alpha {
                // Refuted: try this focus opponent first next time.
                focus[..=k].rotate_right(1);
                break;
            }
        }
        v
    }
}

pub fn choose_move(ctx: &Ctx, st: &State, p: &Params, deadline: Instant) -> SearchResult {
    // ROOT_VERIFY=N: first spend a slice of the budget on a shallow search (depth <= N) against ALL
    // opponents with full root windows; root moves it proves lost are vetoed in the main result
    // when a non-vetoed, non-losing alternative exists. Covers opponents the main search does not
    // move freely (beyond max_opp_search).
    // Not in Constrictor: tested worse there at depths 2, 4 and 8 (400 games each).
    if p.root_verify > 0 && st.alive_count() >= 3 && ctx.mode != crate::board::Mode::Constrictor {
        let now = Instant::now();
        let budget = deadline.saturating_duration_since(now);
        let vd = now + budget * p.root_verify_pct.min(50) / 100;
        let mut q = p.clone();
        q.max_opp_search = 8;
        q.con_max_opp_search = 8;
        q.max_depth = p.root_verify;
        q.root_verify = 0;
        q.root_full = 1;
        q.root_h2h = 0;
        q.con_root_center = 0;
        q.loss_fallback = 0;
        q.focus = 0;
        let v = choose_move_inner(ctx, st, &q, vd);
        let mut r = choose_move_inner(ctx, st, p, deadline);
        let lost = |d: Dir| v.root_scores.iter().any(|x| x.0 == d && x.1 <= crate::eval::LOSS + 1000);
        if v.depth > 0 && r.root_scores.len() > 1 {
            let keep: Vec<(Dir, i32)> = r
                .root_scores
                .iter()
                .copied()
                .filter(|&(d, s)| s > crate::eval::LOSS + 1000 && !lost(d))
                .collect();
            if !keep.is_empty() && lost(r.best) {
                r.best = keep[0].0;
                r.score = keep[0].1;
            }
        }
        r.nodes += v.nodes;
        return r;
    }
    let r = choose_move_inner(ctx, st, p, deadline);
    // LOSS_FALLBACK: the paranoid search (up to max_opp_search opponents all minimising our score)
    // proved every move a loss. Real opponents do not coordinate, so re-search with only the
    // nearest opponent for the remaining time and take its move if it finds a non-losing line.
    if p.loss_fallback != 0
        && r.score != i32::MIN
        && r.score <= crate::eval::LOSS + 1000
        && r.root_scores.len() > 1
        && st.alive_count() >= 3
        && Instant::now() < deadline
    {
        let mut q = p.clone();
        q.max_opp_search = 1;
        q.con_max_opp_search = 1;
        q.loss_fallback = 0;
        let f = choose_move_inner(ctx, st, &q, deadline);
        if f.depth > 0 && f.score > crate::eval::LOSS + 1000 {
            let mut out = f;
            out.nodes += r.nodes;
            return out;
        }
    }
    r
}

fn choose_move_inner(ctx: &Ctx, st: &State, p: &Params, deadline: Instant) -> SearchResult {
    // Search works on its own copy of the ctx with the acceleration tables built.
    let mut c = ctx.clone();
    // Per-game adjustments (all off by default).
    if (p.ring_damage != 0 || p.w_ring_area != 0) && c.shrink_every > 0 {
        c.set_shrink_ring(st.turn, p.ring_damage);
    }
    c.prepare();
    let ctx = &c;
    let duel_p;
    let p = match p.for_game(ctx.mode, st.alive_count()) {
        Some(q) => {
            duel_p = q;
            &duel_p
        }
        None => p,
    };
    let mut s = Searcher::new(ctx, p, deadline, st.snakes.len());
    let mut work = st.clone();
    let st = &mut work;
    let (safe, sk) = st.safe_moves(ctx, 0);
    let mut root: Vec<Dir> = if sk > 0 { safe[..sk].to_vec() } else { DIRS.to_vec() };
    let mut result = SearchResult { best: root[0], score: i32::MIN, depth: 0, nodes: 0, root_scores: vec![] };
    if root.len() == 1 {
        result.best = root[0];
        result.root_scores = vec![(root[0], 0)];
        return result;
    }
    // Focus opponents: alive within opp_radius, nearest first (only with 2+ of them).
    let mut focus: Vec<usize> = Vec::new();
    if p.focus != 0 {
        let me = st.snakes[0].head();
        let mut v: Vec<(i32, usize)> = st
            .snakes
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, o)| o.alive)
            .map(|(i, o)| (ctx.dist(me, o.head()), i))
            .filter(|&(d, _)| d <= p.opp_radius)
            .collect();
        v.sort_unstable();
        if v.len() >= 2 {
            focus = v.iter().take(p.max_focus.max(1)).map(|x| x.1).collect();
        }
    }
    let par = p.threads > 1 && root.len() > 1 && p.root_full == 0;
    // Parallel root: one searcher (own state copy, killers, history, focus order) per root move.
    let shared = AtomicI32::new(i32::MIN + 1);
    let mut slots: Vec<(Dir, Searcher, State, Vec<usize>)> = if par {
        root.iter()
            .map(|&m| {
                let mut sr = Searcher::new(ctx, p, deadline, st.snakes.len());
                sr.shared_alpha = Some(&shared);
                (m, sr, st.clone(), focus.clone())
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut depth = 1;
    let mut no_seed = false;
    while depth <= p.max_depth {
        let mut scores: Vec<(Dir, i32)> = Vec::with_capacity(root.len());
        if par {
            let sane = result.score > crate::eval::LOSS + 1000 && result.score < WIN - 1000;
            let seed = if p.asp > 0 && depth >= 3 && sane && !no_seed { result.score - p.asp } else { i32::MIN + 1 };
            no_seed = false;
            shared.store(seed, Ordering::Relaxed);
            let mut out: Vec<Option<i32>> = vec![None; root.len()];
            std::thread::scope(|sc| {
                let shared = &shared;
                let mut hs = Vec::new();
                for (m, sr, wst, fc) in slots.iter_mut() {
                    let k = root.iter().position(|x| x == m).unwrap();
                    hs.push((k, sc.spawn(move || {
                        let v = sr.root_value(wst, *m, depth, i32::MIN + 1, fc);
                        if sr.aborted {
                            None
                        } else {
                            shared.fetch_max(v, Ordering::Relaxed);
                            Some(v)
                        }
                    })));
                }
                for (k, h) in hs {
                    out[k] = h.join().unwrap();
                }
            });
            s.nodes = slots.iter().map(|x| x.1.nodes).sum();
            if out.iter().any(|x| x.is_none()) {
                s.aborted = true;
                // Keep the completed prefix semantics: only usable if the previous best finished.
                if out[0].is_some() {
                    for (k, v) in out.iter().enumerate() {
                        if let Some(v) = v {
                            scores.push((root[k], *v));
                        }
                    }
                }
            } else {
                if seed > i32::MIN + 1 && out.iter().all(|v| v.unwrap() < seed) {
                    // Every move fell below the seeded bound: values are only upper bounds. Redo unseeded.
                    no_seed = true;
                    continue;
                }
                for (k, v) in out.iter().enumerate() {
                    scores.push((root[k], v.unwrap()));
                }
            }
        } else {
        let mut alpha = i32::MIN + 1;
        for &m in &root {
            let a = if p.root_full != 0 { i32::MIN + 1 } else { alpha - 1 };
            let v = s.root_value(st, m, depth, a, &mut focus);
            if s.aborted {
                break;
            }
            scores.push((m, v));
            if v > alpha {
                alpha = v;
            }
        }
        }
        if s.aborted {
            // Interrupted: the first move (previous best) got an exact value at the new depth;
            // any later move that beat it is better. Use that if enabled.
            if p.partial != 0 && !scores.is_empty() {
                let mut bi = 0;
                for (k, x) in scores.iter().enumerate() {
                    if x.1 > scores[bi].1 {
                        bi = k;
                    }
                }
                if bi != 0 {
                    result.best = scores[bi].0;
                    result.score = scores[bi].1;
                    let m = scores[bi].0;
                    let mut rs = result.root_scores.clone();
                    if let Some(pos) = rs.iter().position(|x| x.0 == m) {
                        let e = rs.remove(pos);
                        rs.insert(0, (e.0, scores[bi].1));
                    }
                    result.root_scores = rs;
                }
            }
            break;
        }
        // Stable sort: best first (keeps previous order on ties).
        scores.sort_by(|a, b| b.1.cmp(&a.1));
        result.best = scores[0].0;
        result.score = scores[0].1;
        result.depth = depth;
        root = scores.iter().map(|x| x.0).collect();
        result.root_scores = scores;
        // Proven win: deeper search can't change the decision.
        if result.score >= WIN - 1000 {
            break;
        }
        // Proven loss with a fallback pending: stop here and leave the time to the fallback.
        if p.loss_fallback != 0 && result.score <= crate::eval::LOSS + 1000 && st.alive_count() >= 3 {
            break;
        }
        depth += 1;
    }
    result.nodes = s.nodes;
    // ROOT_H2H: opponents that are not searched (beyond max_opp_search) get a default move, so the
    // search can pick a cell that one of them can also enter. Drop root moves whose destination is
    // next to the head of any equal-or-longer opponent when a non-losing alternative exists.
    if p.root_h2h != 0 && result.root_scores.len() > 1 {
        let head = st.snakes[0].head();
        let my_len = st.snakes[0].body.len();
        let risky = |d: Dir| -> bool {
            let c = match ctx.step(head, d) {
                Some(c) => c,
                None => return true,
            };
            st.snakes[1..].iter().any(|o| o.alive && o.body.len() >= my_len && ctx.dist(c, o.head()) == 1)
        };
        let keep: Vec<(Dir, i32)> = result
            .root_scores
            .iter()
            .copied()
            .filter(|&(d, v)| v > crate::eval::LOSS + 1000 && !risky(d))
            .collect();
        if !keep.is_empty() && keep.len() < result.root_scores.len() {
            let mut rest: Vec<(Dir, i32)> =
                result.root_scores.iter().copied().filter(|x| !keep.iter().any(|k| k.0 == x.0)).collect();
            // Risky moves stay in the list (for logging) but below every kept move.
            let floor = keep.last().unwrap().1;
            for x in rest.iter_mut() {
                x.1 = x.1.min(floor - 100_000);
            }
            result.best = keep[0].0;
            result.score = keep[0].1;
            let mut all = keep;
            all.append(&mut rest);
            result.root_scores = all;
        }
    }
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
