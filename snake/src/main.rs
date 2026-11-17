//! HTTP server for the Battlesnake API. Config via env:
//!   PORT (default 8000), SNAKE_LOG_DIR (if set, every request is appended to
//!   <dir>/<game_id>.jsonl for later replay analysis), SNAKE_* params (see params.rs).

use axum::{extract::State as AxState, routing::{get, post}, Json, Router};
use snake::api::{GameState, InfoResponse, MoveResponse};
use snake::board::State;
use snake::params::Params;
use snake::search::choose_move;
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct App {
    params: Params,
    /// Per game: our compute time (ms) on the previous turn, to estimate network time from the
    /// engine-reported latency (latency = network + our compute).
    last_ms: std::sync::Mutex<std::collections::HashMap<String, u64>>,
    /// most snakes seen in each game (= start count unless we joined late)
    start_n: std::sync::Mutex<std::collections::HashMap<String, usize>>,
    log_dir: Option<std::path::PathBuf>,
    color: &'static str,
}

fn log_request(app: &App, kind: &str, gs: &GameState, extra: serde_json::Value) {
    if let Some(dir) = &app.log_dir {
        let safe: String = gs.game.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let path = dir.join(format!("{}.jsonl", safe));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let line = serde_json::json!({"kind": kind, "req": gs, "out": extra});
            let _ = writeln!(f, "{}", line);
        }
    }
}

async fn info(AxState(app): AxState<Arc<App>>) -> Json<InfoResponse> {
    Json(InfoResponse {
        apiversion: "1",
        author: "DevSingh05",
        color: app.color,
        head: "default",
        tail: "default",
        version: env!("CARGO_PKG_VERSION"),
    })
}

async fn start(AxState(app): AxState<Arc<App>>, Json(gs): Json<GameState>) -> &'static str {
    eprintln!("[start] game={} ruleset={} map={} timeout={} snakes={}", gs.game.id, gs.game.ruleset.name, gs.game.map, gs.game.timeout, gs.board.snakes.len());
    log_request(&app, "start", &gs, serde_json::Value::Null);
    "ok"
}

async fn end(AxState(app): AxState<Arc<App>>, Json(gs): Json<GameState>) -> &'static str {
    let won = gs.board.snakes.iter().any(|s| s.id == gs.you.id);
    eprintln!("[end] game={} turn={} alive_at_end={}", gs.game.id, gs.turn, won);
    log_request(&app, "end", &gs, serde_json::json!({"alive": won}));
    "ok"
}

async fn mv(AxState(app): AxState<Arc<App>>, Json(gs): Json<GameState>) -> Json<MoveResponse> {
    let t0 = Instant::now();
    // Network estimate: engine latency of our previous answer minus our compute then.
    let reported: u64 = match &gs.you.latency {
        serde_json::Value::String(s) => s.parse().unwrap_or(0),
        serde_json::Value::Number(n) => n.as_u64().unwrap_or(0),
        _ => 0,
    };
    let prev_ms = app.last_ms.lock().unwrap().get(&gs.game.id).copied();
    let mut margin = app.params.latency_ms;
    if let Some(pm) = prev_ms {
        if reported > pm {
            let net = reported - pm;
            // keep at least the configured margin; widen it when the network is slow
            margin = margin.max(net * 3 / 2 + 60);
        }
    }
    let budget = gs.game.timeout.saturating_sub(margin).max(30);
    let budget = if app.params.max_think_ms > 0 { budget.min(app.params.max_think_ms) } else { budget };
    let deadline = t0 + Duration::from_millis(budget);
    let n_start = {
        let mut sn = app.start_n.lock().unwrap();
        if sn.len() > 500 {
            sn.clear();
        }
        let e = sn.entry(gs.game.id.clone()).or_insert(0);
        *e = (*e).max(gs.board.snakes.len());
        *e
    };
    let params = if app.params.duel_only_2p > 0 && n_start > 2 { app.params.without_duel() } else { app.params.clone() };
    let gs2 = gs.clone();
    let res = tokio::task::spawn_blocking(move || {
        let (ctx, st) = State::from_api(&gs2);
        choose_move(&ctx, &st, &params, deadline)
    })
    .await;
    let (mvname, info) = match res {
        Ok(r) => {
            let el = t0.elapsed().as_millis();
            eprintln!("[move] game={} turn={} move={} score={} depth={} nodes={} ms={}", gs.game.id, gs.turn, r.best.name(), r.score, r.depth, r.nodes, el);
            (r.best.name(), serde_json::json!({"move": r.best.name(), "score": r.score, "depth": r.depth, "nodes": r.nodes, "ms": el,
                "root": r.root_scores.iter().map(|(d, s)| (d.name(), *s)).collect::<Vec<_>>()}))
        }
        Err(e) => {
            eprintln!("[move] search panicked: {e}");
            // Fall back to any move that doesn't hit a wall or body next turn.
            let (ctx, st) = State::from_api(&gs);
            let (safe, k) = st.safe_moves(&ctx, 0);
            let m = if k > 0 { safe[0].name() } else { "up" };
            (m, serde_json::json!({"error": e.to_string(), "fallback": m}))
        }
    };
    {
        let mut lm = app.last_ms.lock().unwrap();
        lm.insert(gs.game.id.clone(), t0.elapsed().as_millis() as u64);
        if lm.len() > 500 {
            lm.clear();
        }
    }
    log_request(&app, "move", &gs, info);
    Json(MoveResponse { mv: mvname, shout: String::new() })
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8000);
    let log_dir = std::env::var("SNAKE_LOG_DIR").ok().map(std::path::PathBuf::from);
    if let Some(d) = &log_dir {
        let _ = std::fs::create_dir_all(d);
    }
    let params = Params::from_env();
    eprintln!("params: {:?}", params);
    let app = Arc::new(App { params, last_ms: Default::default(), start_n: Default::default(), log_dir, color: "#E8590C" });
    let router = Router::new()
        .route("/", get(info))
        .route("/start", post(start))
        .route("/move", post(mv))
        .route("/end", post(end))
        .with_state(app);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await.unwrap();
    eprintln!("listening on :{port}");
    axum::serve(listener, router).await.unwrap();
}
