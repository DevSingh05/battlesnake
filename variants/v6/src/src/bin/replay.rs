//! Re-search logged live positions with chosen params.
//!
//! Usage (from snake/):
//!   ./target/release/replay <game.jsonl> <from_turn> <to_turn> <ms> [KEY=VAL,...]
//! Prints, per turn: the move played live, the move/score/depth this build picks, and a board.

use snake::api::GameState;
use snake::board::State;
use snake::params::Params;
use snake::search::choose_move;
use std::time::{Duration, Instant};


fn main() {
    let a: Vec<String> = std::env::args().collect();
    let path = &a[1];
    let from: i32 = a[2].parse().unwrap();
    let to: i32 = a[3].parse().unwrap();
    let ms: u64 = a[4].parse().unwrap();
    // Overrides go through the normal SNAKE_<KEY> env path.
    if let Some(spec) = a.get(5) {
        for kv in spec.split(',').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').expect("KEY=VAL");
            std::env::set_var(format!("SNAKE_{}", k.to_uppercase()), v);
        }
    }
    let p = Params::from_env();
    let text = std::fs::read_to_string(path).unwrap();
    for line in text.lines() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        if v["kind"] != "move" {
            continue;
        }
        let gs: GameState = serde_json::from_value(v["req"].clone()).unwrap();
        if gs.turn < from || gs.turn > to {
            continue;
        }
        let (ctx, st) = State::from_api(&gs);
        let deadline = Instant::now() + Duration::from_millis(ms);
        let r = choose_move(&ctx, &st, &p, deadline);
        let live = v["out"]["move"].as_str().unwrap_or("?");
        let roots: Vec<String> = r.root_scores.iter().map(|(d, s)| format!("{}:{}", d.name(), s)).collect();
        println!(
            "turn {:>3} hp {:>3} len {:>2}  live={:<5} now={:<5} score={} depth={}  [{}]",
            gs.turn, gs.you.health, gs.you.body.len(), live, r.best.name(), r.score, r.depth, roots.join(" ")
        );
        if std::env::var("BOARD").is_ok() {
            for y in (0..ctx.h).rev() {
                let mut row = String::new();
                for x in 0..ctx.w {
                    let c = ctx.idx(x, y);
                    let mut ch = if ctx.hazard[c as usize] > 0 { ',' } else { '.' };
                    if st.food.contains(&c) {
                        ch = 'f';
                    }
                    // Our snake: @ head, o body. Opponent i: X head, number i body.
                    for (i, s) in st.snakes.iter().enumerate() {
                        if let Some(k) = s.body.iter().position(|&b| b == c) {
                            ch = match (i, k) {
                                (0, 0) => '@',
                                (0, _) => 'o',
                                (_, 0) => 'X',
                                _ => (b'0' + i as u8) as char,
                            };
                        }
                    }
                    row.push(ch);
                }
                println!("    {}", row);
            }
        }
    }
}
