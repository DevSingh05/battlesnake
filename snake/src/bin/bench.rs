//! Search benchmark over a fixed set of positions (bench/positions.txt).
//!
//! From snake/:
//!   cargo run --release --bin bench                       # 280 ms per position, current engine
//!   cargo run --release --bin bench -- --params ORDER=1   # with param overrides
//!   cargo run --release --bin bench -- --depth 4          # fixed depth: prints move/score/nodes per
//!                                                         # position (diff two runs to check that a
//!                                                         # speed change does not change decisions)
//!   cargo run --release --bin bench -- --gen              # regenerate the position file
//!
//! Reports average depth reached and nodes per second.

use snake::board::{Ctx, Mode, Snake, State};
use snake::params::Params;
use snake::search::choose_move as choose;
use snake::sim::{setup, spawn_food, Rng};
use std::time::{Duration, Instant};

const POS_FILE: &str = "bench/positions.txt";

/// The state as seat `i` sees it live: itself first, dead snakes removed.
fn perspective(st: &State, i: usize) -> State {
    let mut snakes = vec![st.snakes[i].clone()];
    snakes.extend(st.snakes.iter().enumerate().filter(|(j, s)| *j != i && s.alive).map(|(_, s)| s.clone()));
    State { turn: st.turn, snakes, food: st.food.clone() }
}

fn ctx_for(size: i32) -> Ctx {
    Ctx::new(size, size, Mode::Standard)
}

fn encode(st: &State, size: i32) -> String {
    let mut s = format!("{} {} |", size, st.turn);
    s += &st.food.iter().map(|f| f.to_string()).collect::<Vec<_>>().join(",");
    for sn in &st.snakes {
        s += &format!(
            "|{};{}",
            sn.health,
            sn.body.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",")
        );
    }
    s
}

fn decode(line: &str) -> (Ctx, State) {
    let parts: Vec<&str> = line.split('|').collect();
    let head: Vec<i32> = parts[0].split_whitespace().map(|x| x.parse().unwrap()).collect();
    let (size, turn) = (head[0], head[1]);
    let food: Vec<u16> = parts[1].split(',').filter(|x| !x.is_empty()).map(|x| x.parse().unwrap()).collect();
    let snakes = parts[2..]
        .iter()
        .map(|p| {
            let (h, b) = p.split_once(';').unwrap();
            Snake { body: b.split(',').map(|x| x.parse().unwrap()).collect(), health: h.parse().unwrap(), alive: true }
        })
        .collect();
    (ctx_for(size), State { turn, snakes, food })
}

/// Self-play with the frozen v1 engine at fixed depth (deterministic), sampling positions.
fn generate() {
    let mut out = vec![];
    let mut p = Params::default();
    p.max_depth = 2;
    for (players, games) in [(4usize, 8u64), (2, 6)] {
        for g in 0..games {
            let ctx = ctx_for(11);
            let mut rng = Rng((g + 77 * players as u64).wrapping_mul(0x9E3779B97F4A7C15) | 1);
            let mut st = setup(&ctx, players, &mut rng);
            let mut sample = 0usize;
            while st.alive_count() > 1 && st.turn < 400 {
                let mut moves = vec![snake::board::Dir::Up; players];
                for i in 0..players {
                    if !st.snakes[i].alive {
                        continue;
                    }
                    let view = perspective(&st, i);
                    let r = choose(&ctx, &view, &p, Instant::now() + Duration::from_secs(10));
                    moves[i] = r.best;
                }
                if st.turn >= 5 && st.turn % 41 == 7 {
                    let alive: Vec<usize> = (0..players).filter(|&i| st.snakes[i].alive).collect();
                    let seat = alive[sample % alive.len()];
                    sample += 1;
                    out.push(encode(&perspective(&st, seat), 11));
                }
                st.advance(&ctx, &moves);
                spawn_food(&ctx, &mut st, &mut rng, 1, 15);
            }
        }
    }
    std::fs::create_dir_all("bench").unwrap();
    std::fs::write(POS_FILE, out.join("\n") + "\n").unwrap();
    println!("wrote {} positions to {}", out.len(), POS_FILE);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut ms = 280u64;
    let mut depth: Option<u32> = None;
    let mut p = Params::default();
    let mut limit = usize::MAX;
    let mut verbose = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--gen" => {
                generate();
                return;
            }
            "--ms" => {
                ms = args[i + 1].parse().unwrap();
                i += 1;
            }
            "--depth" => {
                depth = Some(args[i + 1].parse().unwrap());
                i += 1;
            }
            "--limit" => {
                limit = args[i + 1].parse().unwrap();
                i += 1;
            }
            "--params" => {
                for kv in args[i + 1].split(',').filter(|s| !s.is_empty()) {
                    let (k, v) = kv.split_once('=').expect("KEY=VAL");
                    std::env::set_var(format!("SNAKE_{}", k.to_uppercase()), v);
                }
                p = Params::from_env();
                i += 1;
            }
            "-v" => verbose = true,
            a => panic!("unknown arg {a}"),
        }
        i += 1;
    }
    let text = std::fs::read_to_string(POS_FILE).expect("missing bench/positions.txt (run --gen)");
    let positions: Vec<(Ctx, State)> = text.lines().filter(|l| !l.trim().is_empty()).take(limit).map(decode).collect();
    if let Some(d) = depth {
        p.max_depth = d;
    }
    let mut tot_depth = 0u64;
    let mut tot_nodes = 0u64;
    let mut tot_time = 0f64;
    let mut max_el = 0f64;
    for (k, (ctx, st)) in positions.iter().enumerate() {
        let budget = if depth.is_some() { Duration::from_secs(3600) } else { Duration::from_millis(ms) };
        let t0 = Instant::now();
        let r = choose(ctx, st, &p, t0 + budget);
        let el = t0.elapsed().as_secs_f64();
        tot_depth += r.depth as u64;
        tot_nodes += r.nodes;
        tot_time += el;
        max_el = max_el.max(el);
        if depth.is_some() || verbose {
            println!(
                "pos {:3} snakes={} move={:<5} score={:8} depth={:2} nodes={:9} ms={:7.1}",
                k,
                st.snakes.len(),
                r.best.name(),
                r.score,
                r.depth,
                r.nodes,
                el * 1000.0
            );
        }
    }
    let n = positions.len() as f64;
    println!(
        "positions={} {} avg_depth={:.2} nodes={} total_s={:.2} nodes_per_s={:.0} max_ms={:.1}",
        positions.len(),
        match depth {
            Some(d) => format!("fixed_depth={}", d),
            None => format!("ms={}", ms),
        },
        tot_depth as f64 / n,
        tot_nodes,
        tot_time,
        tot_nodes as f64 / tot_time,
        max_el * 1000.0
    );
}
