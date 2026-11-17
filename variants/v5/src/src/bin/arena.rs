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
use snake::sim::{royale_hazards, setup, spawn_food, Rng};
use snake::params::Params;
use snake::search::choose_move;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
       latency_ms, max_think_ms, max_depth, ring_damage, con_walls, duel_opp_radius,
       royale_hunger_health, royale_w_health, con_w_opp_area, con_w_opp_area_sum,
       con_no_trapped, con_max_opp_search, con_reach_cap, w_con_reach, w_con_reach_opp,
       len_lead_target, w_head_danger,
       w_kill_threat, w_edge, w_solo_trapped, w_food_owned, duel_w_opp_area, duel_w_len,
       duel_len_cap, w_aggr, aggr_lead, duel_hunger_health, food_mode, food_contest,
       food_far, parity_pct, eat_bonus, eat_decay_pct, w_tail_ctrl,
       food_hazard_cost, royale_food_mode, royale_eat_bonus, food_empty_dist,
       duel_w_food_dist, duel_eat_bonus, duel_len_lead_target, duel_draw, duel_draw_score);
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

fn play_game(ctx: &Ctx, bots: &[Bot], seat_bot: &[usize], seed: u64, ms: u64, max_turns: i32, early_stop: bool) -> Vec<f64> {
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let n = seat_bot.len();
    let mut ctx = ctx.clone();
    let ctx = &mut ctx;
    let mut side_rng = Rng(seed.wrapping_mul(0xD1B54A32D192ED03) | 1);
    let sides: Vec<u8> = (0..256).map(|_| side_rng.below(4) as u8).collect();
    let mut st = setup(ctx, n, &mut rng);
    let mut death_turn = vec![i32::MAX; n];
    // Last move per seat (a timeout repeats it; we never time out locally).
    while st.alive_count() > if n == 1 { 0 } else { 1 } && st.turn < max_turns {
        if early_stop {
            let mut alive_bots = (0..n).filter(|&i| st.snakes[i].alive).map(|i| seat_bot[i]);
            let first = alive_bots.next();
            if alive_bots.all(|b| Some(b) == first) {
                break;
            }
        }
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
        royale_hazards(ctx, st.turn, &sides);
    }
    // Placement: average rank among snakes that died on the same turn (survivors share the top).
    (0..n)
        .map(|i| {
            let better = (0..n).filter(|&j| death_turn[j] > death_turn[i]).count();
            let same = (0..n).filter(|&j| death_turn[j] == death_turn[i]).count();
            1.0 + better as f64 + (same as f64 - 1.0) / 2.0
        })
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
    let mut early_stop = false;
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
                    "royale" => Mode::Royale,
                    "standard" => Mode::Standard,
                    _ => panic!("unknown mode {v}"),
                }
            }
            "--bot" => bots.push(parse_bot(&v)),
            "--early-stop" => early_stop = v == "1",
            _ => panic!("unknown arg {a}"),
        }
        i += 2;
    }
    if bots.is_empty() {
        bots.push(parse_bot("base:"));
    }
    let mut ctx = Ctx::new(size, size, mode);
    // Arena settings (checked on live games): damage 14 + shrink every 25 on the royale map,
    // hazardDamagePerTurn 15 elsewhere (no hazards there).
    ctx.hazard_damage = if mode == Mode::Royale { 14 } else { 15 };
    if mode == Mode::Royale {
        ctx.shrink_every = 25;
    }
    let nb = bots.len();
    // per bot: games, wins, sum placement, seats
    let stats = Arc::new(Mutex::new(vec![(0usize, 0f64, 0f64); nb]));
    // Per game: mean placement of bot 1 minus mean placement of bot 0 (paired; >0 = bot 0 better).
    let diffs = Arc::new(Mutex::new(Vec::<f64>::new()));
    let next = Arc::new(AtomicUsize::new(0));
    let t0 = Instant::now();
    let mut handles = vec![];
    for _ in 0..jobs {
        let (ctx, bots, stats, next, diffs) = (ctx.clone(), bots.clone(), stats.clone(), next.clone(), diffs.clone());
        handles.push(std::thread::spawn(move || loop {
            let g = next.fetch_add(1, Ordering::SeqCst);
            if g >= games {
                break;
            }
            let seed = seed_base + g as u64;
            let mut seat_bot: Vec<usize> = (0..players).map(|s| (s + g) % nb).collect();
            let mut r = Rng(seed * 7919 + 13);
            r.shuffle(&mut seat_bot);
            let place = play_game(&ctx, &bots, &seat_bot, seed, ms, 2000, early_stop);
            let mut s = stats.lock().unwrap();
            // Win credit: the top-ranked group splits one win.
            let top = place.iter().cloned().fold(f64::INFINITY, f64::min);
            let ties = (0..players).filter(|&j| place[j] == top).count();
            for (seat, &b) in seat_bot.iter().enumerate() {
                s[b].0 += 1;
                if place[seat] == top {
                    s[b].1 += 1.0 / ties as f64;
                }
                s[b].2 += place[seat];
            }
            if nb == 2 {
                let mean = |b: usize| {
                    let v: Vec<f64> = (0..players).filter(|&j| seat_bot[j] == b).map(|j| place[j]).collect();
                    if v.is_empty() { None } else { Some(v.iter().sum::<f64>() / v.len() as f64) }
                };
                if let (Some(a), Some(c)) = (mean(0), mean(1)) {
                    diffs.lock().unwrap().push(c - a);
                }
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
            bot.name, seats, 100.0 * wr, 196.0 * se, place / seats.max(1) as f64
        );
    }
    let d = diffs.lock().unwrap();
    if !d.is_empty() {
        let m = d.iter().sum::<f64>() / d.len() as f64;
        let var = d.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (d.len().max(2) - 1) as f64;
        println!("paired place_diff ({} minus {}) = {:+.3} ±{:.3}  (>0 means {} better, n={})",
            bots[1].name, bots[0].name, m, 1.96 * (var / d.len() as f64).sqrt(), bots[0].name, d.len());
    }
}
