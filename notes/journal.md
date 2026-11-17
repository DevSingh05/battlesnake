# Journal (timestamps EST, from `date`)

## 2026-11-17 03:10
- Read arena.battlesnake.com (4 ladders, Weng-Lin mu-3sigma, matchmaker ~14 min), docs and rules engine
  (cloned into reference/). Digests: notes/01-rules-and-api.md, notes/02-arena-and-hosting.md.
- Language: Rust (fastest per ms of search; most of the top 20 uses it; one static binary to deploy).
- Built v1 (snake/): API server (axum), exact rules port, time-aware Voronoi eval, paranoid alpha-beta with
  iterative deepening. Local arena binary (snake/src/bin/arena.rs) with official start positions and food.
- Self-play sanity: 8 games, 4x v1 at 20 ms/move, games last ~300 turns (no cheap deaths).
- Building the official Go CLI and opening a public tunnel were blocked by the permission checker; tunnel
  needs the user's OK (STATUS "Needs the user").
