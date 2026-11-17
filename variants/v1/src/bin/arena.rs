//! Local in-process arena: plays games between bot configs using the same rules port
//! as the search (board.rs) plus standard food spawning and fixed start placement
//! (ported from reference/rules/board.go). No HTTP, so it is fast and deterministic per seed.
//!
//! Usage (from snake/):
//!   cargo run --release --bin arena -- --games 100 --jobs 6 --ms 60 --players 4 \
//!       --bot base: --bot hungry:W_FOOD_DIST=16,HUNGER_HEALTH=60
//! A bot spec is `name:KEY=VAL,...` with keys from params.rs (upper-case, no SNAKE_ prefix).
//! Seats are filled by cycling through bots (with 2 bots and 4 players: A,B,A,B), seat order
//! shuffled per game. Reports win% and average placement per bot.

use snake::board::{Ctx, Dir, Mode, Snake, State};
use snake::params::Params;
use snake::search::choose_move;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}

#[derive(Clone)]
struct Bot {
    name: String,
    params: Params,
}

fn parse_bot(spec: &str) -> Bot {
    let (name, rest) = spec.split_once(':').unwrap_or((spec, ""));
    // Apply overrides through the same env mechanism, scoped to this parse.
    let mut p = Params::default();
    for kv in rest.split(',').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').expect("bad KEY=VAL");
        set_param(&mut p, &k.to_lowercase(), v);
    }
    Bot { name: name.to_string(), params: p }
}

fn set_param(p: &mut Params, k: &str, v: &str) {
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
       latency_ms, max_think_ms, max_depth);
}

fn perspective(st: &State, i: usize) -> State {
    let mut snakes: Vec<Snake> = Vec::with_capacity(st.snakes.len());
    snakes.push(st.snakes[i].clone());
    for (j, s) in st.snakes.iter().enumerate() {
        if j != i {
            snakes.push(s.clone());
        }
    }
    // Dead snakes are removed from the API board; drop them so the bot sees what it would see live.
    let me = snakes.remove(0);
    let mut out = vec![me];
    out.extend(snakes.into_iter().filter(|s| s.alive));
    State { turn: st.turn, snakes: out, food: st.food.clone() }
}

fn setup(ctx: &Ctx, n: usize, rng: &mut Rng) -> State {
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
    if ctx.mode != Mode::Constrictor {
        if n <= 4 {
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

fn spawn_food(ctx: &Ctx, st: &mut State, rng: &mut Rng, min_food: usize, chance: usize) {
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
    let mut free: Vec<u16> = (0..ctx.cells() as u16)
        .filter(|c| !st.food.contains(c) && !st.snakes.iter().any(|s| s.alive && s.body.contains(c)))
        .collect();
    rng.shuffle(&mut free);
    for c in free.into_iter().take(need) {
        st.food.push(c);
    }
}

/// Returns the placement (1 = winner) of each seat.
fn play_game(ctx: &Ctx, bots: &[Bot], seat_bot: &[usize], seed: u64, ms: u64, max_turns: i32) -> Vec<usize> {
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let n = seat_bot.len();
    let mut st = setup(ctx, n, &mut rng);
    let mut death_turn = vec![i32::MAX; n];
    // Last move per seat (a timeout repeats it; we never time out locally).
    while st.alive_count() > if n == 1 { 0 } else { 1 } && st.turn < max_turns {
        let mut moves = vec![Dir::Up; n];
        for i in 0..n {
            if !st.snakes[i].alive {
                continue;
            }
            let view = perspective(&st, i);
            let deadline = Instant::now() + Duration::from_millis(ms);
            let r = choose_move(ctx, &view, &bots[seat_bot[i]].params, deadline);
            moves[i] = r.best;
        }
        st.advance(ctx, &moves);
        for i in 0..n {
            if !st.snakes[i].alive && death_turn[i] == i32::MAX {
                death_turn[i] = st.turn;
            }
        }
        spawn_food(ctx, &mut st, &mut rng, 1, 15);
    }
    // Placement: survivors share 1st; then by later death.
    (0..n)
        .map(|i| 1 + (0..n).filter(|&j| death_turn[j] > death_turn[i]).count())
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut games = 20usize;
    let mut jobs = 4usize;
    let mut ms = 50u64;
    let mut players = 4usize;
    let mut size = 11i32;
    let mut mode = Mode::Standard;
    let mut seed_base = 1000u64;
    let mut bots: Vec<Bot> = vec![];
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        let v = args.get(i + 1).cloned().unwrap_or_default();
        match a.as_str() {
            "--games" => games = v.parse().unwrap(),
            "--jobs" => jobs = v.parse().unwrap(),
            "--ms" => ms = v.parse().unwrap(),
            "--players" => players = v.parse().unwrap(),
            "--size" => size = v.parse().unwrap(),
            "--seed" => seed_base = v.parse().unwrap(),
            "--mode" => {
                mode = match v.as_str() {
                    "constrictor" => Mode::Constrictor,
                    _ => Mode::Standard,
                }
            }
            "--bot" => bots.push(parse_bot(&v)),
            _ => panic!("unknown arg {a}"),
        }
        i += 2;
    }
    if bots.is_empty() {
        bots.push(parse_bot("base:"));
    }
    let ctx = Ctx { w: size, h: size, mode, hazard_damage: 0, hazard: vec![0; (size * size) as usize] };
    let nb = bots.len();
    // per bot: games, wins, sum placement, seats
    let stats = Arc::new(Mutex::new(vec![(0usize, 0f64, 0usize); nb]));
    let next = Arc::new(AtomicUsize::new(0));
    let t0 = Instant::now();
    let mut handles = vec![];
    for _ in 0..jobs {
        let (ctx, bots, stats, next) = (ctx.clone(), bots.clone(), stats.clone(), next.clone());
        handles.push(std::thread::spawn(move || loop {
            let g = next.fetch_add(1, Ordering::SeqCst);
            if g >= games {
                break;
            }
            let seed = seed_base + g as u64;
            let mut seat_bot: Vec<usize> = (0..players).map(|s| (s + g) % nb).collect();
            let mut r = Rng(seed * 7919 + 13);
            r.shuffle(&mut seat_bot);
            let place = play_game(&ctx, &bots, &seat_bot, seed, ms, 2000);
            let mut s = stats.lock().unwrap();
            for (seat, &b) in seat_bot.iter().enumerate() {
                s[b].0 += 1;
                // Win credit split among tied winners.
                if place[seat] == 1 {
                    let ties = place.iter().filter(|&&p| p == 1).count();
                    s[b].1 += 1.0 / ties as f64;
                }
                s[b].2 += place[seat];
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    let s = stats.lock().unwrap();
    println!("games={} players={} ms={} size={} elapsed={:.1}s", games, players, ms, size, t0.elapsed().as_secs_f64());
    for (b, bot) in bots.iter().enumerate() {
        let (seats, wins, place) = s[b];
        let wr = wins / seats.max(1) as f64;
        let se = (wr * (1.0 - wr) / seats.max(1) as f64).sqrt();
        println!(
            "{:<16} seats={:<5} win%={:5.1} ±{:4.1}  avg_place={:.2}",
            bot.name, seats, 100.0 * wr, 196.0 * se, place as f64 / seats.max(1) as f64
        );
    }
}
