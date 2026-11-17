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
    /// Constrictor override for max_opp_search (-1 = keep).
    pub con_max_opp_search: i32,
    /// Constrictor survival term: reachable cells through walls, capped (0 = off).
    pub con_reach_cap: i32,
    pub w_con_reach: i32,
    pub w_con_reach_opp: i32,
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
            con_walls: 0,
            duel_opp_radius: 0,
            royale_hunger_health: 0,
            royale_w_health: -1,
            con_w_opp_area: -1,
            con_w_opp_area_sum: -1,
            con_no_trapped: 0,
            con_max_opp_search: -1,
            con_reach_cap: 0,
            w_con_reach: 30,
            w_con_reach_opp: 15,
        }
    }
}

impl Params {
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
        if mode == Mode::Royale {
            if self.royale_hunger_health > 0 {
                q.hunger_health = self.royale_hunger_health;
                changed = true;
            }
            if self.royale_w_health >= 0 {
                q.w_health = self.royale_w_health;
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
            latency_ms, max_think_ms, max_depth, ring_damage, con_walls, duel_opp_radius,
            royale_hunger_health, royale_w_health, con_w_opp_area, con_w_opp_area_sum,
            con_no_trapped, con_max_opp_search, con_reach_cap, w_con_reach, w_con_reach_opp
        );
        p
    }
}
