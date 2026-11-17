# STATUS (single source of truth)

Last updated: 2026-11-17 03:10 EST. Times are US Eastern.

## Live
- **Not on the ladder yet.** Waiting on one thing from the user (see "Needs the user").
- Local server: `variants/v1/snake` on `localhost:7400` (requests logged to `replays/live/v1/`).

## Needs the user
1. **Hosting approval.** Two choices (details in `notes/02-arena-and-hosting.md`):
   - Tonight/now: let us expose the Mac with a free Cloudflare quick tunnel. Run from
     /Users/devsingh/Developer/battlesnake: `cloudflared tunnel --no-autoupdate --url http://localhost:7400`
     (prints a https://...trycloudflare.com URL). The Mac must stay awake with the lid open.
   - Better: create an Oracle Cloud Always Free account (us-ashburn-1) and we deploy there.
2. **Register the snake** at arena.battlesnake.com (sign in with GitHub, create snake with the URL,
   engine region US-EAST, join Standard first, then Duels/Royale/Constrictor).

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
