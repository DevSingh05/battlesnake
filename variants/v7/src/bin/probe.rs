//! Position probe: re-run the search on a logged request and print the root scores.
//!
//! Usage (from snake/):
//!   ./target/release/probe <replay.jsonl> <turn> <ms> [KEY=VAL,...] [KEY=VAL,...] ...
//! Each extra argument is one param set (same keys as the arena bot specs; "-" = defaults),
//! so several settings can be compared on the same position.

use snake::api::GameState;
use snake::board::State;
use snake::params::Params;
use snake::search::choose_move;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: probe <replay.jsonl> <turn> <ms> [KEY=VAL,...]...");
        std::process::exit(2);
    }
    let turn: i32 = args[2].parse().unwrap();
    let ms: u64 = args[3].parse().unwrap();
    let text = std::fs::read_to_string(&args[1]).expect("read replay");
    let mut gs: Option<GameState> = None;
    for line in text.lines() {
        let v: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if v["kind"] != "move" {
            continue;
        }
        if v["req"]["turn"].as_i64() == Some(turn as i64) {
            gs = Some(serde_json::from_value(v["req"].clone()).expect("parse request"));
            break;
        }
    }
    let gs = gs.expect("turn not found");
    let (ctx, st) = State::from_api(&gs);
    let sets: Vec<String> = if args.len() > 4 { args[4..].to_vec() } else { vec!["-".into()] };
    println!("turn {} mode {:?} snakes {}", turn, ctx.mode, st.snakes.len());
    for spec in sets {
        let mut p = Params::default();
        if spec != "-" {
            for kv in spec.split(',').filter(|s| !s.is_empty()) {
                let (k, v) = kv.split_once('=').expect("KEY=VAL");
                p.set(&k.to_lowercase(), v);
            }
        }
        let r = choose_move(&ctx, &st, &p, Instant::now() + Duration::from_millis(ms));
        let roots: Vec<String> = r.root_scores.iter().map(|(d, s)| format!("{}={}", d.name(), s)).collect();
        println!("{:<60} -> {:<5} depth {:>2}  [{}]", spec, r.best.name(), r.depth, roots.join(" "));
    }
}
