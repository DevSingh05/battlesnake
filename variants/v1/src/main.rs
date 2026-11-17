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
    let budget = gs.game.timeout.saturating_sub(app.params.latency_ms).max(30);
    let budget = if app.params.max_think_ms > 0 { budget.min(app.params.max_think_ms) } else { budget };
    let deadline = t0 + Duration::from_millis(budget);
    let app2 = app.clone();
    let gs2 = gs.clone();
    let res = tokio::task::spawn_blocking(move || {
        let (ctx, st) = State::from_api(&gs2);
        choose_move(&ctx, &st, &app2.params, deadline)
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
            ("up", serde_json::json!({"error": e.to_string()}))
        }
    };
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
    let app = Arc::new(App { params, log_dir, color: "#E8590C" });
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
