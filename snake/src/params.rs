//! All tunable weights and switches. Each can be overridden by an environment variable
//! `SNAKE_<NAME>` (e.g. SNAKE_W_AREA=12) so experiments stay additive: new ideas go in
//! behind a param with the old behaviour as the default.

#[derive(Clone, Debug)]
pub struct Params {
    pub w_area: i32,
    pub w_opp_area: i32,
    pub w_opp_area_sum: i32,
    pub w_trapped: i32,
    pub w_len: i32,
    pub len_cap: i32,
    pub w_len_raw: i32,
    pub len_soft_cap: i32,
    pub hunger_health: i32,
    pub w_food_dist: i32,
    pub w_starve: i32,
    pub w_no_food: i32,
    pub w_health: i32,
    pub w_hazard_area: i32,
    pub w_in_hazard: i32,
    pub w_opp_alive: i32,
    /// Max opponents searched exactly (others play a cheap default move).
    pub max_opp_search: usize,
    /// Opponents whose head is farther than this (Manhattan) from ours are not searched.
    pub opp_radius: i32,
    /// Milliseconds kept back from the game timeout for network latency.
    pub latency_ms: u64,
    /// Hard cap on search time in ms (0 = none).
    pub max_think_ms: u64,
    pub max_depth: u32,
    /// Royale: extra damage per turn on the border ring of the safe zone once the next shrink
    /// turn is reached inside search (0 = off; ~4 = expected 14/4 for one random side).
    pub ring_damage: i32,
    /// Royale eval: penalty per owned safe cell on the next-shrink ring, and for the head on it,
    /// once the next shrink is at most ring_k turns away (0 = off).
    pub w_ring_area: i32,
    pub w_ring_head: i32,
    pub ring_k: i32,
    /// Constrictor: territory BFS treats every body cell as a permanent wall (tails never move).
    pub con_walls: i32,
    /// 1v1 (two snakes alive): override for opp_radius (0 = no override).
    pub duel_opp_radius: i32,
    /// Royale overrides (0 / -1 = keep the base value).
    pub royale_hunger_health: i32,
    pub royale_w_health: i32,
    /// Constrictor overrides (-1 = keep the base value).
    pub con_w_opp_area: i32,
    pub con_w_opp_area_sum: i32,
    /// Constrictor: skip the area-below-length trapped penalty (length grows every turn there).
    pub con_no_trapped: i32,
    /// Constrictor: penalty per step of head distance from the centre (0 = off).
    pub w_con_center: i32,
    /// Constrictor root tie-break margin toward the centre (0 = off).
    pub con_root_center: i32,
    /// Constrictor override for max_opp_search (-1 = keep).
    pub con_max_opp_search: i32,
    /// Constrictor survival term: reachable cells through walls, capped (0 = off).
    pub con_reach_cap: i32,
    pub w_con_reach: i32,
    pub w_con_reach_opp: i32,
    // ---- Added eval features (all default off = old behaviour) ----
    /// Hunger also triggers while our length lead over the longest opponent is below this.
    /// (Old behaviour: 2, i.e. hungry when my_len <= max_opp_len + 1.)
    pub len_lead_target: i32,
    /// Penalty per opponent head (length >= ours) at Manhattan distance 2 from our head.
    pub w_head_danger: i32,
    /// Bonus per shorter opponent head at Manhattan distance 2 (we threaten it).
    pub w_kill_threat: i32,
    /// Penalty when our head is on the board edge (doubled in a corner).
    pub w_edge: i32,
    /// Penalty per missing cell when the cells we can reach alone (time-aware flood fill,
    /// ignoring other heads) are fewer than our length.
    pub w_solo_trapped: i32,
    /// Bonus per food in our territory (capped at 3 food).
    pub w_food_owned: i32,
    /// Duel-phase overrides (exactly one opponent alive); -1 = use the normal value.
    pub duel_w_opp_area: i32,
    pub duel_w_len: i32,
    pub duel_len_cap: i32,
    /// Aggression: when our length lead over an opponent is >= aggr_lead, reward being close
    /// to its head (per cell of Manhattan distance, nearest such opponent).
    pub w_aggr: i32,
    pub aggr_lead: i32,
    /// Duel override for hunger_health (-1 = off).
    pub duel_hunger_health: i32,
    /// 0 = old food term (distance to Voronoi-owned food only; no food on board scored as
    /// "no food"). 1 = own distance to nearest food, +food_contest if not ours, capped at
    /// food_far; an empty board is neutral (the search never spawns food).
    pub food_mode: i32,
    pub food_contest: i32,
    pub food_far: i32,
    /// Checkerboard parity discount on territory, percent of the excess over 2*min(b,w)+1.
    pub parity_pct: i32,
    /// Bonus for eating inside the search, decaying by eat_decay_pct per ply (0 = off).
    pub eat_bonus: i32,
    pub eat_decay_pct: i32,
    /// Weight on (tails in our territory) - (max tails in an opponent's territory).
    pub w_tail_ctrl: i32,
    /// FOOD_MODE=1 only: food distance = health cost (hazard steps cost hazard damage too).
    pub food_hazard_cost: i32,
    /// Royale overrides for food_mode / eat_bonus (-1 = inherit).
    pub royale_food_mode: i32,
    pub royale_eat_bonus: i32,
    /// FOOD_MODE=1: distance charged (when hungry) for a board with no food (0 = old v3).
    pub food_empty_dist: i32,
    /// Duel overrides applied at the root when exactly two snakes are alive (-1 = inherit).
    pub duel_w_food_dist: i32,
    pub duel_eat_bonus: i32,
    pub duel_len_lead_target: i32,
    /// Duel overrides for w_len_raw / len_soft_cap (-1 = inherit).
    pub duel_w_len_raw: i32,
    pub duel_len_soft_cap: i32,
    /// 1 = server applies the DUEL_* overrides only in games that STARTED with 2 snakes (real Duels),
    /// not in 4-player games reduced to 1v1. Server-side only (main.rs); 0 = off.
    pub duel_only_2p: i32,
    /// 1 = in a 1v1 search, a mutual elimination scores duel_draw_score instead of a loss.
    pub duel_draw: i32,
    pub duel_draw_score: i32,
    /// Move ordering: 1 = killer move (ours) + killer/history ordering of opponent moves.
    pub order: u32,
    /// 1 = when every root move is a proven loss with 2+ opponents searched, re-search with one.
    pub loss_fallback: u32,
    /// 1 = below the root reply, opponents are assumed not to make moves that kill themselves.
    pub opp_no_suicide: u32,
    /// 1 = root filter: avoid cells next to any equal-or-longer opponent head if an alternative exists.
    pub root_h2h: u32,
    /// >0 = shallow all-opponent verification depth (see search.rs); pct = share of the time budget.
    pub root_verify: u32,
    pub root_verify_pct: u32,
    /// internal: full alpha window for every root move (exact root scores).
    pub root_full: u32,
    /// Search threads: >1 searches the root moves in parallel (one thread per root move, shared alpha).
    pub threads: u32,
    /// Parallel root only: start each depth with alpha = previous best - asp (0 = off); re-search on fail-low.
    pub asp: i32,
    /// Focus search: 1 = below the first opponent reply, only one focus opponent (plus any
    /// opponent whose head is within focus_reach of ours) moves freely; the root value is the
    /// minimum over one search per focus opponent (needs 2+ opponents within opp_radius).
    pub focus: u32,
    pub focus_reach: i32,
    /// Max number of focus opponents (nearest first) when focus is on.
    pub max_focus: usize,
    /// Horizon extension: up to this many extra plies along a line while an enemy head is
    /// within ext_dist of ours at the leaf.
    pub ext: u32,
    pub ext_dist: i32,
    /// 1 = also extend (same ext budget) when we have a single safe move.
    pub ext_forced: u32,
    /// 1 = smarter default move for unsearched opponents (avoid cells next to equal/longer
    /// heads, food pull when hungry or short, slight centre pull).
    pub smart_default: u32,
    /// 1 = use the completed root moves of an interrupted iteration.
    pub partial: u32,
    /// Local arena only: this bot gets time_pct % of the arena's --ms per move.
    pub time_pct: u64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            w_area: 10,
            w_opp_area: 4,
            w_opp_area_sum: 0,
            w_trapped: 400,
            w_len: 60,
            len_cap: 4,
            w_len_raw: 5,
            len_soft_cap: 20,
            hunger_health: 40,
            w_food_dist: 8,
            w_starve: 3000,
            w_no_food: 300,
            w_health: 1,
            w_hazard_area: 3,
            w_in_hazard: 40,
            w_opp_alive: 300,
            max_opp_search: 2,
            opp_radius: 8,
            latency_ms: 150,
            max_think_ms: 0,
            max_depth: 40,
            ring_damage: 0,
            w_ring_area: 0,
            w_ring_head: 0,
            ring_k: 10,
            con_walls: 0,
            duel_opp_radius: 0,
            royale_hunger_health: 0,
            royale_w_health: -1,
            con_w_opp_area: -1,
            con_w_opp_area_sum: -1,
            con_no_trapped: 0,
            w_con_center: 0,
            con_root_center: 0,
            con_max_opp_search: -1,
            con_reach_cap: 0,
            w_con_reach: 30,
            w_con_reach_opp: 15,
            len_lead_target: 2,
            w_head_danger: 0,
            w_kill_threat: 0,
            w_edge: 0,
            w_solo_trapped: 0,
            w_food_owned: 0,
            duel_w_opp_area: -1,
            duel_w_len: -1,
            duel_len_cap: -1,
            w_aggr: 0,
            aggr_lead: 2,
            duel_hunger_health: -1,
            food_mode: 0,
            food_contest: 3,
            food_far: 20,
            parity_pct: 0,
            eat_bonus: 0,
            eat_decay_pct: 85,
            w_tail_ctrl: 0,
            food_hazard_cost: 0,
            royale_food_mode: -1,
            royale_eat_bonus: -1,
            food_empty_dist: 0,
            duel_w_food_dist: -1,
            duel_eat_bonus: -1,
            duel_len_lead_target: -1,
            duel_w_len_raw: -1,
            duel_len_soft_cap: -1,
            duel_only_2p: 0,
            duel_draw: 0,
            duel_draw_score: -500,
            order: 0,
            loss_fallback: 0,
            opp_no_suicide: 0,
            root_h2h: 0,
            root_verify: 0,
            root_verify_pct: 15,
            root_full: 0,
            threads: 1,
            asp: 0,
            focus: 0,
            focus_reach: 1,
            max_focus: 3,
            ext: 0,
            ext_dist: 2,
            ext_forced: 0,
            smart_default: 0,
            partial: 0,
            time_pct: 100,
        }
    }
}

impl Params {
    /// Set one param by its lower-case field name (used by the arena / probe bot specs).
    pub fn set(&mut self, k: &str, v: &str) {
        let p = self;
    macro_rules! s {
        ($($f:ident),*) => {
            match k {
                $( stringify!($f) => { p.$f = v.parse().expect("bad value"); } )*
                _ => panic!("unknown param {k}"),
            }
        };
    }
    s!(w_area, w_opp_area, w_opp_area_sum, w_trapped, w_len, len_cap, w_len_raw,
       len_soft_cap, hunger_health, w_food_dist, w_starve, w_no_food, w_health,
       w_hazard_area, w_in_hazard, w_opp_alive, max_opp_search, opp_radius,
       latency_ms, max_think_ms, max_depth, ring_damage, w_ring_area, w_ring_head, ring_k, con_walls, loss_fallback, opp_no_suicide, root_h2h, root_verify, root_verify_pct, root_full, threads, asp, duel_opp_radius,
       royale_hunger_health, royale_w_health, con_w_opp_area, con_w_opp_area_sum,
       con_no_trapped, w_con_center, con_root_center, con_max_opp_search, con_reach_cap, w_con_reach, w_con_reach_opp,
       len_lead_target, w_head_danger,
       w_kill_threat, w_edge, w_solo_trapped, w_food_owned, duel_w_opp_area, duel_w_len,
       duel_len_cap, w_aggr, aggr_lead, duel_hunger_health, food_mode, food_contest,
       food_far, parity_pct, eat_bonus, eat_decay_pct, w_tail_ctrl,
       food_hazard_cost, royale_food_mode, royale_eat_bonus, food_empty_dist,
       duel_w_food_dist, duel_eat_bonus, duel_len_lead_target, duel_w_len_raw, duel_len_soft_cap, duel_draw, duel_draw_score,
       duel_only_2p, order, focus, focus_reach, max_focus, ext, ext_dist, ext_forced,
       smart_default, partial, time_pct);
}

    /// Per-mode overrides picked from the game mode and the number of alive snakes.
    /// Returns None when nothing changes (the default: every override is off).
    pub fn for_game(&self, mode: crate::board::Mode, alive: usize) -> Option<Params> {
        use crate::board::Mode;
        let mut q = self.clone();
        let mut changed = false;
        if alive == 2 && self.duel_opp_radius > 0 {
            q.opp_radius = self.duel_opp_radius;
            changed = true;
        }
        if alive == 2 && self.duel_w_food_dist >= 0 {
            q.w_food_dist = self.duel_w_food_dist;
            changed = true;
        }
        if alive == 2 && self.duel_eat_bonus >= 0 {
            q.eat_bonus = self.duel_eat_bonus;
            changed = true;
        }
        if alive == 2 && self.duel_len_lead_target >= 0 {
            q.len_lead_target = self.duel_len_lead_target;
            changed = true;
        }
        if alive == 2 && self.duel_w_len_raw >= 0 {
            q.w_len_raw = self.duel_w_len_raw;
            changed = true;
        }
        if alive == 2 && self.duel_len_soft_cap >= 0 {
            q.len_soft_cap = self.duel_len_soft_cap;
            changed = true;
        }
        if mode == Mode::Royale {
            if self.royale_hunger_health > 0 {
                q.hunger_health = self.royale_hunger_health;
                changed = true;
            }
            if self.royale_w_health >= 0 {
                q.w_health = self.royale_w_health;
                changed = true;
            }
            if self.royale_food_mode >= 0 {
                q.food_mode = self.royale_food_mode;
                changed = true;
            }
            if self.royale_eat_bonus >= 0 {
                q.eat_bonus = self.royale_eat_bonus;
                changed = true;
            }
        }
        if mode == Mode::Constrictor {
            if self.con_w_opp_area >= 0 {
                q.w_opp_area = self.con_w_opp_area;
                changed = true;
            }
            if self.con_max_opp_search >= 0 {
                q.max_opp_search = self.con_max_opp_search as usize;
                changed = true;
            }
            if self.con_w_opp_area_sum >= 0 {
                q.w_opp_area_sum = self.con_w_opp_area_sum;
                changed = true;
            }
        }
        if changed { Some(q) } else { None }
    }

    pub fn from_env() -> Self {
        let mut p = Params::default();
        macro_rules! env_override {
            ($($field:ident),*) => {
                $(
                    let key = concat!("SNAKE_", stringify!($field)).to_uppercase();
                    if let Ok(v) = std::env::var(&key) {
                        if let Ok(x) = v.parse() { p.$field = x; }
                    }
                )*
            };
        }
        env_override!(
            w_area, w_opp_area, w_opp_area_sum, w_trapped, w_len, len_cap, w_len_raw,
            len_soft_cap, hunger_health, w_food_dist, w_starve, w_no_food, w_health,
            w_hazard_area, w_in_hazard, w_opp_alive, max_opp_search, opp_radius,
            latency_ms, max_think_ms, max_depth, ring_damage, w_ring_area, w_ring_head, ring_k, con_walls, loss_fallback, opp_no_suicide, root_h2h, root_verify, root_verify_pct, root_full, threads, asp, duel_opp_radius,
            royale_hunger_health, royale_w_health, con_w_opp_area, con_w_opp_area_sum,
            con_no_trapped, w_con_center, con_root_center, con_max_opp_search, con_reach_cap, w_con_reach, w_con_reach_opp,
            len_lead_target, w_head_danger,
            w_kill_threat, w_edge, w_solo_trapped, w_food_owned, duel_w_opp_area, duel_w_len,
            duel_len_cap, w_aggr, aggr_lead, duel_hunger_health, food_mode, food_contest,
            food_far, parity_pct, eat_bonus, eat_decay_pct, w_tail_ctrl,
            food_hazard_cost, royale_food_mode, royale_eat_bonus, food_empty_dist,
            duel_w_food_dist, duel_eat_bonus, duel_len_lead_target, duel_w_len_raw, duel_len_soft_cap, duel_draw, duel_draw_score, duel_only_2p,
            order, focus, focus_reach, max_focus, ext, ext_dist, ext_forced, smart_default,
            partial, time_pct
        );
        p
    }
}

impl Params {
    /// Copy with every DUEL_* override switched off (used for 4-player games that reach 1v1
    /// when DUEL_ONLY_2P=1).
    pub fn without_duel(&self) -> Params {
        let mut q = self.clone();
        q.duel_w_opp_area = -1;
        q.duel_w_len = -1;
        q.duel_len_cap = -1;
        q.duel_hunger_health = -1;
        q.duel_w_food_dist = -1;
        q.duel_eat_bonus = -1;
        q.duel_len_lead_target = -1;
        q.duel_w_len_raw = -1;
        q.duel_len_soft_cap = -1;
        q
    }
}
