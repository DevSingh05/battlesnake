//! Static evaluation from snake 0's point of view.
//!
//! Core signal: time-aware Voronoi territory (multi-source BFS from every head,
//! where a body segment blocks a cell only until it would have moved away).

use crate::board::{Ctx, Mode, State, DIRS};
use crate::params::Params;

pub const WIN: i32 = 1_000_000;
pub const LOSS: i32 = -1_000_000;

pub struct Territory {
    pub area: [i32; 16],
    /// Distance from each snake to its nearest food it reaches first (or tied), 999 if none.
    pub food_dist: [i32; 16],
    /// Number of hazard cells owned.
    pub hazard_area: [i32; 16],
    /// Owned cells on the next-shrink ring (border of the safe zone; Royale, see Ctx::ring).
    pub ring_area: [i32; 16],
    /// Number of food cells owned.
    pub food_owned: [i32; 16],
    /// Owned cells on the even checkerboard colour.
    pub area_even: [i32; 16],
    /// Number of snake tails (any snake) inside each snake's territory.
    pub tails_owned: [i32; 16],
    /// Snake 0's own (solo, time-aware) distance to the nearest food, plus the contest penalty
    /// when that food is not in our territory. -1 = not computed, 0 when the board has no food,
    /// 999 when food exists but none is reachable.
    pub food_d0: i32,
}

impl Territory {
    /// Territory with checkerboard parity: a snake alternates colours, so a region with b dark
    /// and w light cells has at most 2*min(b,w)+1 usable cells. `pct` = how much of the
    /// excess to discount (0 = plain area, 100 = full parity bound).
    #[inline]
    pub fn parity_area(&self, i: usize, pct: i32) -> i32 {
        let a = self.area[i];
        if pct == 0 {
            return a;
        }
        let e = self.area_even[i];
        let bound = 2 * e.min(a - e) + 1;
        let excess = (a - bound).max(0);
        a - pct * excess / 100
    }
}

/// Multi-source BFS. Cells reached first by exactly one snake belong to it; ties go to
/// the strictly longer snake, otherwise nobody.
pub fn territory(ctx: &Ctx, st: &State) -> Territory {
    territory_ex(ctx, st, false, None)
}

/// walls = true: body cells never free up (constrictor, where every tail stays put).
pub fn territory_opt(ctx: &Ctx, st: &State, walls: bool) -> Territory {
    territory_ex(ctx, st, walls, None)
}

/// Like `territory_opt`, optionally also computing `food_d0` (see Territory). `food` =
/// (penalty for food that we do not own, hazard-aware flag). With the flag set, food_d0 is the
/// health it costs to reach the food (1 per step plus hazard damage on hazard cells; stepping
/// onto the food cell itself takes no hazard damage, as in the rules).
/// Uses the u128 bitboard version when the ctx is prepared (search does that) and the board has
/// at most 128 cells (hazard-aware food cost on a hazard board uses the scalar version).
#[inline]
pub fn territory_ex(ctx: &Ctx, st: &State, walls: bool, food: Option<(i32, bool)>) -> Territory {
    let hz_food = matches!(food, Some((_, true))) && ctx.hazard_damage > 0;
    if ctx.prepared && ctx.bitboard_ok() && !hz_food {
        territory_bb(ctx, st, walls, food.map(|f| f.0))
    } else {
        territory_scalar(ctx, st, walls, food)
    }
}

/// Bodies as bitboards with their free-up schedule: segment k of a length-l snake frees its
/// cell after l - k moves, unless the next segment toward the head shares the cell (stacked).
struct BodyClock<'a> {
    st: &'a State,
    max_len: usize,
    walls: bool,
}

impl<'a> BodyClock<'a> {
    fn initial(&self) -> u128 {
        let mut b = 0u128;
        for s in &self.st.snakes {
            if s.alive {
                for &c in &s.body {
                    b |= 1u128 << c;
                }
            }
        }
        b
    }
    /// Clear the cells that become free at step d.
    #[inline]
    fn step(&self, d: usize, blocked: &mut u128) {
        if self.walls || d > self.max_len {
            return;
        }
        for s in &self.st.snakes {
            let l = s.body.len();
            if !s.alive || d > l {
                continue;
            }
            let k = l - d;
            let c = s.body[k];
            if k == 0 || s.body[k - 1] != c {
                *blocked &= !(1u128 << c);
            }
        }
    }
}

/// Bitboard BFS (boards up to 128 cells, ctx prepared). Same result as the scalar BFS,
/// except that a cell reached at the same step by 3+ snakes always goes to the strictly
/// longest of them (the scalar BFS is visit-order dependent there).
pub fn territory_bb(ctx: &Ctx, st: &State, walls: bool, food_contest: Option<i32>) -> Territory {
    let n = st.snakes.len();
    let mut t = Territory {
        area: [0; 16],
        food_dist: [999; 16],
        hazard_area: [0; 16],
        ring_area: [0; 16],
        food_owned: [0; 16],
        area_even: [0; 16],
        tails_owned: [0; 16],
        food_d0: -1,
    };
    let mut food_bb = 0u128;
    for &f in &st.food {
        food_bb |= 1u128 << f;
    }
    let max_len = st.snakes.iter().filter(|s| s.alive).map(|s| s.body.len()).max().unwrap_or(0);
    let clock = BodyClock { st, max_len, walls };
    let mut blocked = clock.initial();
    let mut claimed = 0u128;
    let mut owned = [0u128; 16];
    let mut front = [0u128; 16];
    let mut lens = [0usize; 16];
    let mut alive = [false; 16];
    for (i, s) in st.snakes.iter().enumerate() {
        if !s.alive {
            continue;
        }
        let hb = 1u128 << s.body[0];
        lens[i] = s.body.len();
        if claimed & hb != 0 {
            continue;
        }
        alive[i] = true;
        claimed |= hb;
        owned[i] = hb;
        front[i] = hb;
        if food_bb & hb != 0 {
            t.food_dist[i] = 0;
        }
    }
    let mut d = 0usize;
    loop {
        d += 1;
        clock.step(d, &mut blocked);
        let avail = ctx.bb_full & !claimed & !blocked;
        let mut reach = [0u128; 16];
        let mut any = 0u128;
        for i in 0..n {
            if front[i] != 0 {
                reach[i] = ctx.expand(front[i]) & avail;
                any |= reach[i];
            }
        }
        if any == 0 {
            break;
        }
        claimed |= any;
        for i in 0..n {
            let r = reach[i];
            if r == 0 {
                front[i] = 0;
                continue;
            }
            let mut lose = 0u128;
            for j in 0..n {
                if j != i && reach[j] != 0 && lens[j] >= lens[i] {
                    lose |= reach[j];
                }
            }
            let nw = r & !lose;
            front[i] = nw;
            owned[i] |= nw;
            if nw & food_bb != 0 && t.food_dist[i] == 999 {
                t.food_dist[i] = d as i32;
            }
        }
    }
    for i in 0..n {
        if alive[i] {
            t.area[i] = owned[i].count_ones() as i32;
            t.hazard_area[i] = (owned[i] & ctx.bb_hazard).count_ones() as i32;
            t.ring_area[i] = (owned[i] & !ctx.bb_hazard & ctx.bb_ring).count_ones() as i32;
            t.food_owned[i] = (owned[i] & food_bb).count_ones() as i32;
            t.area_even[i] = (owned[i] & ctx.bb_even).count_ones() as i32;
        }
    }
    for s in &st.snakes {
        if s.alive {
            let tb = 1u128 << *s.body.last().unwrap();
            for i in 0..n {
                if owned[i] & tb != 0 {
                    t.tails_owned[i] += 1;
                    break;
                }
            }
        }
    }
    if let Some(pen) = food_contest {
        t.food_d0 = if st.food.is_empty() {
            0
        } else if !st.snakes[0].alive {
            999
        } else {
            // Solo BFS from our head, same body timing, ignoring other heads.
            let hb = 1u128 << st.snakes[0].body[0];
            let mut best = 999i32;
            if food_bb & hb != 0 {
                best = if owned[0] & hb != 0 { 0 } else { pen };
            }
            let mut blocked = clock.initial();
            let mut seen = hb;
            let mut fr = hb;
            let mut d = 0usize;
            while pen < 0 || (d as i32) < best {
                d += 1;
                clock.step(d, &mut blocked);
                let nf = ctx.expand(fr) & !seen & !blocked;
                if nf == 0 {
                    break;
                }
                seen |= nf;
                fr = nf;
                let fo = nf & food_bb;
                if fo != 0 {
                    if fo & owned[0] != 0 {
                        best = best.min(d as i32);
                    }
                    if fo & !owned[0] != 0 {
                        best = best.min(d as i32 + pen);
                    }
                }
            }
            best
        };
    }
    t
}

/// Reference BFS (any board size).
pub fn territory_scalar(ctx: &Ctx, st: &State, walls: bool, food: Option<(i32, bool)>) -> Territory {
    let cells = ctx.cells();
    let n = st.snakes.len();
    // free_at[c]: number of moves after which the cell is free (0 = free now).
    let mut free_at = [0u16; crate::board::MAX_CELLS];
    for s in &st.snakes {
        if !s.alive {
            continue;
        }
        let l = s.body.len();
        for (k, &c) in s.body.iter().enumerate() {
            let t = if walls { u16::MAX } else { (l - k) as u16 };
            if t > free_at[c as usize] {
                free_at[c as usize] = t;
            }
        }
    }
    let mut owner = [u8::MAX; crate::board::MAX_CELLS]; // 255 = unreached, 254 = contested
    let mut dist = [u16::MAX; crate::board::MAX_CELLS];
    let mut olen = [0u16; crate::board::MAX_CELLS];
    let mut cur: Vec<u16> = Vec::with_capacity(cells);
    let mut nxt: Vec<u16> = Vec::with_capacity(cells);
    for (i, s) in st.snakes.iter().enumerate() {
        if !s.alive {
            continue;
        }
        let h = s.head() as usize;
        if dist[h] == 0 {
            // two heads on one cell can't happen for alive snakes; keep first
            continue;
        }
        dist[h] = 0;
        owner[h] = i as u8;
        olen[h] = s.len() as u16;
        cur.push(h as u16);
    }
    let mut d: u16 = 0;
    while !cur.is_empty() {
        d += 1;
        nxt.clear();
        for &c in &cur {
            let o = owner[c as usize];
            if o == 254 {
                continue; // contested cells don't propagate
            }
            let len = olen[c as usize];
            for dir in DIRS {
                if let Some(nc) = ctx.step(c, dir) {
                    let ni = nc as usize;
                    if free_at[ni] > d {
                        continue;
                    }
                    if dist[ni] == u16::MAX {
                        dist[ni] = d;
                        owner[ni] = o;
                        olen[ni] = len;
                        nxt.push(nc);
                    } else if dist[ni] == d && owner[ni] != o && owner[ni] != 254 {
                        // tie at same distance
                        if len > olen[ni] {
                            owner[ni] = o;
                            olen[ni] = len;
                        } else if len == olen[ni] {
                            owner[ni] = 254;
                        }
                    }
                }
            }
        }
        std::mem::swap(&mut cur, &mut nxt);
    }
    let mut t = Territory {
        area: [0; 16],
        food_dist: [999; 16],
        hazard_area: [0; 16],
        ring_area: [0; 16],
        food_owned: [0; 16],
        area_even: [0; 16],
        tails_owned: [0; 16],
        food_d0: -1,
    };
    for s in &st.snakes {
        if s.alive {
            let o = owner[*s.body.last().unwrap() as usize];
            if (o as usize) < n {
                t.tails_owned[o as usize] += 1;
            }
        }
    }
    for c in 0..cells {
        let o = owner[c];
        if (o as usize) < n {
            t.area[o as usize] += 1;
            let (x, y) = ctx.xy(c as u16);
            if (x + y) & 1 == 0 {
                t.area_even[o as usize] += 1;
            }
            if ctx.hazard[c] > 0 {
                t.hazard_area[o as usize] += 1;
            } else if ctx.ring[c] > 0 {
                t.ring_area[o as usize] += 1;
            }
        }
    }
    for &f in &st.food {
        let o = owner[f as usize];
        if (o as usize) < n {
            t.food_owned[o as usize] += 1;
            let fd = dist[f as usize] as i32;
            if fd < t.food_dist[o as usize] {
                t.food_dist[o as usize] = fd;
            }
        }
    }
    if let Some((pen, hz)) = food {
        t.food_d0 = if st.food.is_empty() {
            0
        } else if !st.snakes[0].alive {
            999
        } else if hz && ctx.hazard_damage > 0 {
            food_health_cost(ctx, st, &free_at, &owner, pen)
        } else {
            // Solo BFS from our head, same body timing as above, ignoring other heads.
            let mut sd = [u16::MAX; crate::board::MAX_CELLS];
            let h = st.snakes[0].head();
            sd[h as usize] = 0;
            cur.clear();
            cur.push(h);
            let mut d: u16 = 0;
            while !cur.is_empty() {
                d += 1;
                nxt.clear();
                for &c in &cur {
                    for dir in DIRS {
                        if let Some(nc) = ctx.step(c, dir) {
                            let ni = nc as usize;
                            if sd[ni] != u16::MAX || free_at[ni] > d {
                                continue;
                            }
                            sd[ni] = d;
                            nxt.push(nc);
                        }
                    }
                }
                std::mem::swap(&mut cur, &mut nxt);
            }
            let mut best = 999i32;
            for &f in &st.food {
                let fd = sd[f as usize];
                if fd != u16::MAX {
                    let v = fd as i32 + if owner[f as usize] == 0 { 0 } else { pen };
                    best = best.min(v);
                }
            }
            best
        };
    }
    t
}

/// Cheapest health cost for snake 0 to reach any food (Dijkstra; body timing by step count),
/// plus `pen` when the food is not in our territory. 999 if unreachable.
fn food_health_cost(ctx: &Ctx, st: &State, free_at: &[u16], owner: &[u8], pen: i32) -> i32 {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let mut is_food = [false; crate::board::MAX_CELLS];
    for &f in &st.food {
        is_food[f as usize] = true;
    }
    let mut best_cost = [i32::MAX; crate::board::MAX_CELLS];
    let h = st.snakes[0].head();
    best_cost[h as usize] = 0;
    let mut heap = BinaryHeap::new();
    heap.push(Reverse((0i32, 0u16, h)));
    let mut best = 999i32;
    while let Some(Reverse((cost, steps, c))) = heap.pop() {
        if cost > best_cost[c as usize] || cost >= best {
            continue;
        }
        if is_food[c as usize] && steps > 0 {
            let v = cost + if owner[c as usize] == 0 { 0 } else { pen };
            best = best.min(v);
            continue;
        }
        let ns = steps + 1;
        for dir in DIRS {
            if let Some(nc) = ctx.step(c, dir) {
                let ni = nc as usize;
                if free_at[ni] > ns {
                    continue;
                }
                let mut step_cost = 1;
                if !is_food[ni] {
                    step_cost += ctx.hazard[ni] as i32 * ctx.hazard_damage;
                    if ctx.ring_damage != 0 && ctx.ring[ni] != 0 && st.turn + ns as i32 >= ctx.ring_turn {
                        step_cost += ctx.ring_damage;
                    }
                }
                let nc_cost = cost + step_cost;
                if nc_cost < best_cost[ni] {
                    best_cost[ni] = nc_cost;
                    heap.push(Reverse((nc_cost, ns, nc)));
                }
            }
        }
    }
    best
}

/// Cells snake `i` can reach on its own (time-aware: a body cell opens once that segment
/// has moved away), ignoring where other heads go. Stops counting at `cap`.
pub fn solo_reach(ctx: &Ctx, st: &State, i: usize, cap: i32) -> i32 {
    let mut free_at = [0u16; crate::board::MAX_CELLS];
    for s in &st.snakes {
        if !s.alive {
            continue;
        }
        let l = s.body.len();
        for (k, &c) in s.body.iter().enumerate() {
            let t = (l - k) as u16;
            if t > free_at[c as usize] {
                free_at[c as usize] = t;
            }
        }
    }
    let mut seen = [false; crate::board::MAX_CELLS];
    let h = st.snakes[i].head();
    seen[h as usize] = true;
    let mut cur = vec![h];
    let mut nxt = Vec::new();
    let mut count = 0;
    let mut d: u16 = 0;
    while !cur.is_empty() {
        d += 1;
        nxt.clear();
        for &c in &cur {
            for dir in DIRS {
                if let Some(nc) = ctx.step(c, dir) {
                    let ni = nc as usize;
                    if seen[ni] || free_at[ni] > d {
                        continue;
                    }
                    seen[ni] = true;
                    count += 1;
                    if count >= cap {
                        return count;
                    }
                    nxt.push(nc);
                }
            }
        }
        std::mem::swap(&mut cur, &mut nxt);
    }
    count
}

pub fn evaluate(ctx: &Ctx, st: &State, p: &Params) -> i32 {
    let me = &st.snakes[0];
    if !me.alive {
        return LOSS;
    }
    let alive_opp = st.snakes[1..].iter().filter(|s| s.alive).count() as i32;
    if alive_opp == 0 && st.snakes.len() > 1 {
        return WIN;
    }
    let food_contest =
        if p.food_mode == 1 && ctx.mode != Mode::Constrictor { Some((p.food_contest, p.food_hazard_cost != 0)) } else { None };
    let t = territory_ex(ctx, st, p.con_walls != 0 && ctx.mode == Mode::Constrictor, food_contest);
    let my_area = t.parity_area(0, p.parity_pct);
    let mut max_opp_area = 0;
    let mut max_opp_len = 0i32;
    let mut sum_opp_area = 0;
    for (i, s) in st.snakes.iter().enumerate().skip(1) {
        if s.alive {
            let a = t.parity_area(i, p.parity_pct);
            max_opp_area = max_opp_area.max(a);
            sum_opp_area += a;
            max_opp_len = max_opp_len.max(s.len() as i32);
        }
    }
    let my_len = me.len() as i32;
    let mut score = 0i32;
    let duel = alive_opp == 1;
    let pick = |v: i32, duel_v: i32| if duel && duel_v >= 0 { duel_v } else { v };
    let w_opp_area = pick(p.w_opp_area, p.duel_w_opp_area);
    let w_len = pick(p.w_len, p.duel_w_len);
    let len_cap = pick(p.len_cap, p.duel_len_cap);
    let hunger_health = pick(p.hunger_health, p.duel_hunger_health);

    // Territory.
    score += p.w_area * my_area;
    if alive_opp > 0 {
        score -= w_opp_area * max_opp_area;
        score -= p.w_opp_area_sum * sum_opp_area / alive_opp.max(1);
    }
    if p.w_tail_ctrl != 0 && alive_opp > 0 {
        let mut mx = 0;
        for (i, s) in st.snakes.iter().enumerate().skip(1) {
            if s.alive {
                mx = mx.max(t.tails_owned[i]);
            }
        }
        score += p.w_tail_ctrl * (t.tails_owned[0] - mx);
    }
    // Trapped: territory smaller than our length is a slow death.
    let con = ctx.mode == Mode::Constrictor;
    if my_area < my_len && !(con && p.con_no_trapped != 0) {
        score -= p.w_trapped * (my_len - my_area);
    }
    // Constrictor survival: cells reachable through permanent walls = turns left to live.
    if con && p.con_reach_cap > 0 {
        let cap = p.con_reach_cap;
        score += p.w_con_reach * reach_walls(ctx, st, 0, cap);
        for (i, s) in st.snakes.iter().enumerate().skip(1) {
            if s.alive {
                score += p.w_con_reach_opp * (cap - reach_walls(ctx, st, i, cap));
            }
        }
    }

    // Length advantage (capped: being a little longer than everyone matters most).
    if ctx.mode != Mode::Constrictor {
        let diff = (my_len - max_opp_len).clamp(-len_cap, len_cap);
        score += w_len * diff;
        score += p.w_len_raw * my_len.min(p.len_soft_cap);

        // Hunger: pull toward reachable food when health is low or we're short.
        let hungry = me.health < hunger_health || my_len - max_opp_len < p.len_lead_target;
        if p.food_mode == 1 {
            // Our own distance to the nearest food (contested food costs extra). The search
            // spawns no food, so an empty board is neutral rather than starvation.
            let fd = t.food_d0;
            if st.food.is_empty() {
                // No food left in this line (the search spawns none). Score it like food at a
                // typical distance so that an opponent eating the last food is not a relief.
                if hungry {
                    score -= p.w_food_dist * p.food_empty_dist;
                }
            } else {
                if fd < 999 {
                    if hungry {
                        score -= p.w_food_dist * fd.min(p.food_far);
                    }
                    if me.health <= fd {
                        score -= p.w_starve;
                    }
                } else {
                    if hungry {
                        score -= p.w_food_dist * p.food_far;
                    }
                    if me.health < hunger_health {
                        score -= p.w_no_food;
                    }
                }
            }
        } else {
        let fd = t.food_dist[0];
        if fd < 999 {
            if hungry {
                score -= p.w_food_dist * fd;
            }
            if me.health <= fd {
                score -= p.w_starve; // can't reach our nearest food in time
            }
        } else if me.health < hunger_health {
            score -= p.w_no_food;
        }
        }
        score += p.w_health * me.health / 10;
        if p.w_food_owned != 0 {
            score += p.w_food_owned * t.food_owned[0].min(3);
        }
    }

    // Head-to-head pressure, aggression and edges.
    if p.w_head_danger != 0 || p.w_kill_threat != 0 || p.w_aggr != 0 {
        let mh = me.head();
        let mut aggr_d = i32::MAX;
        for s in st.snakes.iter().skip(1) {
            if !s.alive {
                continue;
            }
            let d = ctx.dist(mh, s.head());
            let ol = s.len() as i32;
            if d == 2 {
                if ol >= my_len {
                    score -= p.w_head_danger;
                } else {
                    score += p.w_kill_threat;
                }
            }
            if my_len - ol >= p.aggr_lead {
                aggr_d = aggr_d.min(d);
            }
        }
        if aggr_d != i32::MAX {
            score -= p.w_aggr * aggr_d;
        }
    }
    // Constrictor: stay central (open space lasts longest there; corners get sealed early).
    if p.w_con_center != 0 && ctx.mode == Mode::Constrictor {
        let (x, y) = ctx.xy(me.head());
        let d = (2 * x - (ctx.w - 1)).abs() + (2 * y - (ctx.h - 1)).abs();
        score -= p.w_con_center * d / 2;
    }
    if p.w_edge != 0 {
        let (x, y) = ctx.xy(me.head());
        let ex = (x == 0 || x == ctx.w - 1) as i32;
        let ey = (y == 0 || y == ctx.h - 1) as i32;
        score -= p.w_edge * (ex + ey);
    }
    if p.w_solo_trapped != 0 {
        let r = solo_reach(ctx, st, 0, my_len);
        if r < my_len {
            score -= p.w_solo_trapped * (my_len - r);
        }
    }

    // Hazards (Royale): owning hazard cells is worth less.
    score -= p.w_hazard_area * t.hazard_area[0];
    if ctx.hazard[me.head() as usize] > 0 {
        score -= p.w_in_hazard;
    }
    // Royale: cells on the border of the safe zone may turn into hazard at the next shrink.
    // Applies when the next shrink is at most ring_k turns after this node.
    if p.w_ring_area != 0 && ctx.ring_turn != i32::MAX && ctx.ring_turn - st.turn <= p.ring_k {
        score -= p.w_ring_area * t.ring_area[0];
        if ctx.ring[me.head() as usize] > 0 {
            score -= p.w_ring_head;
        }
    }

    // Fewer opponents is better.
    score -= p.w_opp_alive * alive_opp;
    score
}

/// Number of cells snake i can reach (BFS from its head, every body cell a wall, other heads'
/// neighbourhoods ignored), stopping at cap.
pub fn reach_walls(ctx: &Ctx, st: &State, i: usize, cap: i32) -> i32 {
    let mut seen = [false; crate::board::MAX_CELLS];
    for s in &st.snakes {
        if s.alive {
            for &c in &s.body {
                seen[c as usize] = true;
            }
        }
    }
    let mut stack: [u16; crate::board::MAX_CELLS] = [0; crate::board::MAX_CELLS];
    let mut sp = 0;
    stack[sp] = st.snakes[i].head();
    sp += 1;
    let mut n = 0;
    while sp > 0 {
        sp -= 1;
        let c = stack[sp];
        for d in DIRS {
            if let Some(nc) = ctx.step(c, d) {
                if !seen[nc as usize] {
                    seen[nc as usize] = true;
                    n += 1;
                    if n >= cap {
                        return cap;
                    }
                    stack[sp] = nc;
                    sp += 1;
                }
            }
        }
    }
    n
}
