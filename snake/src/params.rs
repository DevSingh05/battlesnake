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
        }
    }
}

impl Params {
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
            latency_ms, max_think_ms, max_depth
        );
        p
    }
}
