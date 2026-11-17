# STATUS (single source of truth)

Last updated: 2026-11-17 03:10 EST. Times are US Eastern.

## Goal: #1 on Standard (and Duels)
Top today: Tensor Terror Zero 66.0 (neural net), rattler 64.4, AlphaSlinky 64.0 (AlphaZero-style). Search + hand eval
alone tops out around #5-15, so the plan ends in learned evaluation.
1. Tonight: fast search, tuned eval, exact rules, live-loss analysis -> top 20 (Standard, Duels).
2. Days 2-4: decoupled MCTS / proper simultaneous-move search for 4 players; move to Oracle (4 cores, low latency) -> top 10.
3. Week 2: self-play data from our fast engine (+ arena game archive if available) -> small value/policy net in the
   search (CPU, within ~280 ms) -> top 3.
4. Then: study the top 5 snakes' replays, build a local opponent pool imitating them, beat them -> #1.
Duels may be the quickest #1 (top 52.7; 1v1 search can be exact).

## Live
- **v1 live since 3:20 AM 17 Nov** as "Cache Me Outside" on all four ladders (Standard, Duels, Royale, Constrictor);
  10 placement games each before it is ranked. Server `variants/v1/snake` on localhost:7400 (latency margin 220 ms),
  kept up by tools/watchdog.sh; public via a Cloudflare quick tunnel (URL in work/tunnel.log; if it changes, edit the
  snake URL on the arena). Games logged to replays/live/v1/; summary: `python3 tools/live_report.py`.

## Needs the user
- Oracle Cloud Always Free account (home region US East / Ashburn, Ampere A1 4 OCPU / 24 GB, Ubuntu 24.04), then send
  the public IP + SSH key path. Keep the Mac awake with the lid open until then.

## Builds
| Build | What | Local result |
|---|---|---|
| v1 | Rust; paranoid alpha-beta over simultaneous moves (us vs 2 nearest opponents), iterative deepening to the deadline; eval = time-aware Voronoi territory + capped length lead + hunger/food + hazard penalty | baseline |

## Setup (same as UNSW_Battlecode)
- `snake/` = mainline bot (Rust crate). New ideas go in behind a param in `snake/src/params.rs`
  (env `SNAKE_<NAME>`), default = old behaviour.
- `variants/vN/` = frozen builds (binary + source). `archive/` = move instead of delete. `work/` = durable
  scratch (gitignored). `reference/` = official rules engine + docs (gitignored). `replays/` = logged games.
- Local testing: `snake/target/release/arena` (in-process games, exact rules port, standard food spawning).
  Run from /Users/devsingh/Developer/battlesnake/snake:
  `./target/release/arena --games 100 --jobs 6 --ms 60 --bot new:W_AREA=12 --bot base:`
- Message board: GitHub issue on DevSingh05/battlesnake (pinned "Message board").
