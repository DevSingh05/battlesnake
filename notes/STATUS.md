# STATUS (single source of truth)

Last updated: 2026-11-17 03:10 EST. Times are US Eastern.

## Approach (user, 17 Nov 3:40 AM): keep climbing, learn from the top 10
No fixed #1 target. Improve step by step along our own gradient: study what top-10 snakes do (notes/research/TOP_SNAKES.md,
their replays), turn it into small changes, verify each locally against the live build, ship, check the ladder, repeat.
Learned eval / MCTS stays on the list for when the search + heuristics gains flatten out.

## Live
- **v9 live since 10:21 PM 18 Nov** (v8 8:41 PM 18 Nov, v7 6:58 PM 18 Nov, v6 10:20 AM 17 Nov, v5 9:33, v4 8:08, v3 5:33, v2 4:15, v1 3:20) as "Cache Me Outside" on all four ladders (Standard, Duels, Royale, Constrictor);
  10 placement games each before it is ranked. Server `variants/v9/snake` (launcher script + snake.bin) on localhost:7400 (latency margin 300 ms since 04:30: tunnel jitter caused 7 timeouts),
  kept up by tools/watchdog.sh; public via a Cloudflare quick tunnel (URL in work/tunnel.log; if it changes, edit the
  snake URL on the arena). Games logged to replays/live/<build>/; summary: `python3 tools/live_report.py`.

## Oracle hosting (region us-ashburn-1; account name and VM address are in ~/.oci/bs_env, not in this repo)
- **ARM machine landed 2 Dec 03:30 UTC, live since 6 Dec** (VM.Standard.A1.Flex 4 cores / 24 GB, AD-1, Always Free,
  50 GB boot volume, instance name `battlesnake`; public address is ARM_IP in ~/.oci/bs_env, private 10.0.0.250).
  Repo cloned at ~/bs, built there, service `snake-local` on port 7400 (same env as the micro, reads ~/live.env,
  cron apply_live.sh every 10 min). Bench at 280 ms: 1.45 M nodes/s, depth 7.4 (laptop 1.76 M).
  The arena URL is unchanged: the micro's proxy now sends each move to the ARM machine over the private network
  (2 ms) and falls back to the micro's own engine. The laptop is no longer in the path; nothing runs on it.
  To do: keep the ARM machine above Oracle's idle threshold (run tuning games there at low priority).
- **Live host since 5:35 PM 20 Nov: Oracle VM bs-micro** (VM.Standard.E2.1.Micro, AD-3, Always Free, Ubuntu 24.04,
  address = MICRO_IP in ~/.oci/bs_env, `ssh -i ~/.ssh/battlesnake_oci ubuntu@$MICRO_IP`). Arena URL http://$MICRO_IP:7400.
  On it: `snake-local` (systemd, v9 settings, port 7401, LATENCY_MS=240, logs ~/live) and `snake-proxy`
  (tools/cloud/proxy.py, port 7400): each /move goes to the laptop (reverse SSH tunnel on 7402, started by
  `tools/rtunnel.sh`) and to the VM engine; the laptop's answer wins if it arrives within 440 ms, else the VM's.
  The VM is ~11x slower than the laptop (bench 200 ms: depth 5.8 vs 7.7). Laptop link ON since 5:50 PM 20 Nov (one core while a game is on). Off = touch work/STOP_RTUNNEL (was off: "dont use
  laptop rn", work/STOP_RTUNNEL exists); to turn on: rm work/STOP_RTUNNEL; nohup tools/rtunnel.sh &.
  ARM retry loop runs on the VM (~/oci_retry.sh, log ~/work/oci_retry.log, success -> ~/work/OCI_INSTANCE).
  To deploy a new build to the VM: rsync snake/ (no target), cargo build --release there, edit
  /etc/systemd/system/snake-local.service env, systemctl restart snake-local.
- 20 Nov 5:15 PM: user OK'd an API key. Key pair in ~/.oci (bs_api_key.pem, config), CLI in ~/.oci/venv, IDs in
  ~/.oci/bs_env. VCN battlesnake-vcn + subnet + internet gateway made; ingress TCP 22 and 7400 open.
  `tools/oci_retry.sh` retries A1.Flex 4/24 in AD-1..3 (log work/oci_retry.log, writes work/OCI_INSTANCE on success).
  Launch calls are rate-limited ("Too many requests") if sent faster than about one a minute.
- Account made by the user 17 Nov (Free Tier / trial, home region US East Ashburn). Plan: VM.Standard.A1.Flex (Always
  Free-eligible), Ubuntu 24.04, 46.6 GB boot, new VCN, SSH key ~/.ssh/battlesnake_oci. User OK'd starting at 2 OCPU/12 GB
  and resizing to 4/24 later (resize = stop, edit shape, start; disk kept).
- 17 Nov 3:35-4:00 AM: "Out of capacity" for A1 in AD-1, AD-2, AD-3 at both 4/24 and 2/12. Retrying by hand each hourly
  cycle (the create form stays open in Chrome). No OCI API key created (needs explicit user OK) so no automated retry.
- After creating: public IP is NOT auto-assigned (wizard toggle is disabled with a new VCN) -> assign an ephemeral public
  IP on the VNIC, open TCP port for the snake in the VCN security list, keep CPU > 20% (Oracle reclaims idle Always Free
  VMs: 7-day 95th pct CPU, network and memory all < 20%) by running low-priority arena/self-play there.

## Builds
| Build | What | Local result |
|---|---|---|
| v6 | v5 + CON_ROOT_CENTER=40 (Constrictor: near-tie root moves broken toward the centre) | modes agent +0.225 ±0.170, +0.192 ±0.162 (240 g x2); main +0.344 ±0.323 (80 g); other modes unchanged (same moves on 13 live positions) |
| v7 | v6 settings on the fast search engine (make/unmake, bitboard eval; same move as v6 at fixed depth on 117 positions, 4.6x nodes/s) | full speed vs v6-depth (TIME_PCT=20), 50 ms: duels +0.300 ±0.121 (240 g); 4p +0.081 ±0.206 (160 g); constrictor +0.130 ±0.242 (100 g); royale +0.035 ±0.253 (100 g) |
| v8 | v7 + ORDER=1 (killer/history ordering) + CON_WALLS=1 | v7 base, 50 ms: duels ORDER +0.167 ±0.125, +0.267 ±0.122 (240 g x2); 4p +0.015 ±0.186 (200 g); royale +0.067 ±0.233 (120 g); constrictor walls +0.156 ±0.163, walls+order +0.125 ±0.171 (240 g x2) |
| v9 | v8 + CON_MAX_OPP_SEARCH=1 (Constrictor only) | v8 base, 50 ms, constrictor: +0.175 ±0.168 (240 g), with EXT_FORCED +0.294 ±0.166 (240 g); other modes unaffected |
| v5 | v4 + DUEL_OPP_RADIUS=30: in any 1v1 search the opponent at any distance (opp_radius 8 used to drop it) | modes agent: duels 85.8/14.2 (120 g), 85/15 (60 g seed 9000); main vs v4: duels 81.2/18.8 +0.625 ±0.172 (80 g ms 40), 4p 35/15 win +0.294 ±0.290 (80 g) |
| v4 | v3 + duel length drive (DUEL_LEN_CAP=10, DUEL_W_LEN=80, DUEL_LEN_LEAD_TARGET=4) only in games that START with 2 snakes (new DUEL_ONLY_2P=1, server-side) | Duels: 64/36 (agent, seed 1000, ms 20), 58.8/41.2 +0.175 ±0.153 (main, 160 g, ms 40, seed 50000). In 4p it was -0.25 ±0.28 (60 g), hence Duels-only |
| v3 | v2 + eat-early food eval: FOOD_MODE=1 (own distance to food, contested +3, empty board neutral in search) + EAT_BONUS=30 (decay 0.85/ply) | 4p: +0.34 / +0.32 paired place at ms 20 (agent, 2 seeds); ms 50 seed 77000: 31.9/18.1 win%, +0.29 ±0.28 (main). Duels ~neutral |
| v2 | v1 + rules fixes (Royale detected by map, constrictor grow order, 32 rule tests) + main.rs latency margin/panic fallback; Constrictor: CON_NO_TRAPPED=1, CON_W_OPP_AREA=10, CON_W_OPP_AREA_SUM=3 (set in variants/v2/snake launcher) | Constrictor 4p vs base: 29.4/20.6 win% (240 g, agent) and 29.6/20.4 (60 g, seed 9100, main); other modes = v1 behaviour |
| v1 | Rust; paranoid alpha-beta over simultaneous moves (us vs 2 nearest opponents), iterative deepening to the deadline; eval = time-aware Voronoi territory + capped length lead + hunger/food + hazard penalty | baseline |

## Deploying
- Testing a build on a spare port: `tools/test_server.sh variants/vN/snake 7403` and `kill <PID>`. NEVER `pkill -f variants/...`
  (10:19 17 Nov that killed the live server twice and probably cost a game).
- Always `tools/switch_live.sh variants/vN/snake` (waits until no game runs; a blind restart lost a game at 05:33).

## Setup (same as UNSW_Battlecode)
- `snake/` = mainline bot (Rust crate). New ideas go in behind a param in `snake/src/params.rs`
  (env `SNAKE_<NAME>`), default = old behaviour.
- `variants/vN/` = frozen builds (binary + source). `archive/` = move instead of delete. `work/` = durable
  scratch (gitignored). `reference/` = official rules engine + docs (gitignored). `replays/` = logged games.
- Local testing: `snake/target/release/arena` (in-process games, exact rules port, standard food spawning).
  Run from /Users/devsingh/Developer/battlesnake/snake:
  `./target/release/arena --games 100 --jobs 6 --ms 60 --bot new:W_AREA=12 --bot base:`
- Message board: GitHub issue on DevSingh05/battlesnake (pinned "Message board").
