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
}

/// Multi-source BFS. Cells reached first by exactly one snake belong to it; ties go to
/// the strictly longer snake, otherwise nobody.
pub fn territory(ctx: &Ctx, st: &State) -> Territory {
    territory_opt(ctx, st, false)
}

/// walls = true: body cells never free up (constrictor, where every tail stays put).
pub fn territory_opt(ctx: &Ctx, st: &State, walls: bool) -> Territory {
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
    let mut t = Territory { area: [0; 16], food_dist: [999; 16], hazard_area: [0; 16] };
    for c in 0..cells {
        let o = owner[c];
        if (o as usize) < n {
            t.area[o as usize] += 1;
            if ctx.hazard[c] > 0 {
                t.hazard_area[o as usize] += 1;
            }
        }
    }
    for &f in &st.food {
        let o = owner[f as usize];
        if (o as usize) < n {
            let fd = dist[f as usize] as i32;
            if fd < t.food_dist[o as usize] {
                t.food_dist[o as usize] = fd;
            }
        }
    }
    t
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
    let t = territory_opt(ctx, st, p.con_walls != 0 && ctx.mode == Mode::Constrictor);
    let my_area = t.area[0];
    let mut max_opp_area = 0;
    let mut max_opp_len = 0i32;
    let mut sum_opp_area = 0;
    for (i, s) in st.snakes.iter().enumerate().skip(1) {
        if s.alive {
            max_opp_area = max_opp_area.max(t.area[i]);
            sum_opp_area += t.area[i];
            max_opp_len = max_opp_len.max(s.len() as i32);
        }
    }
    let my_len = me.len() as i32;
    let mut score = 0i32;

    // Territory.
    score += p.w_area * my_area;
    if alive_opp > 0 {
        score -= p.w_opp_area * max_opp_area;
        score -= p.w_opp_area_sum * sum_opp_area / alive_opp.max(1);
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
        let diff = (my_len - max_opp_len).clamp(-p.len_cap, p.len_cap);
        score += p.w_len * diff;
        score += p.w_len_raw * my_len.min(p.len_soft_cap);

        // Hunger: pull toward reachable food when health is low or we're short.
        let fd = t.food_dist[0];
        let hungry = me.health < p.hunger_health || my_len <= max_opp_len + 1;
        if fd < 999 {
            if hungry {
                score -= p.w_food_dist * fd;
            }
            if me.health <= fd {
                score -= p.w_starve; // can't reach our nearest food in time
            }
        } else if me.health < p.hunger_health {
            score -= p.w_no_food;
        }
        score += p.w_health * me.health / 10;
    }

    // Hazards (Royale): owning hazard cells is worth less.
    score -= p.w_hazard_area * t.hazard_area[0];
    if ctx.hazard[me.head() as usize] > 0 {
        score -= p.w_in_hazard;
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
