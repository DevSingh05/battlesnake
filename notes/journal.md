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

## 2026-11-17 03:41
- Live: 9 games so far (Standard 4p, Duels, Royale, Constrictor), our snake alive at the end of every one. Move time ~281 ms,
  engine-reported latency ~320-330 ms (network ~40 ms via the Cloudflare tunnel).
- Research agent done: notes/research/TOP_SNAKES.md. Key: paranoid 2-opponent coalition = too passive in 4p (honey_badger
  data); focus search, food fixes (empty board != starving, contested-food gradient, hunger ~85), timeout safety,
  horizon extension. Routed to the search / eval / modes agents.
- main.rs: latency-adaptive margin + safe-move fallback on panic (not deployed yet; ships with next build).
- CPU shared with session ai_coliseum_AIC2025: /Users/devsingh/Developer/.cpu_share/ (8/8 split, my agents capped at 5 jobs, nice 10).
- Oracle A1: out of capacity in all three Ashburn ADs at 4/24 and 2/12. Retrying hourly by hand.

## 2026-11-17 04:15
- First live loss: Constrictor 27f34360, self-trap turn 18. Rules/modes agent found the trapped penalty (area < length)
  dominated root scores; skipping it in Constrictor + higher opponent-area weight wins clearly in local 4p constrictor.
- Merged modes branch (rule tests, Royale-by-map detection: live Royale games had been played as Standard).
- **v2 deployed 04:15**: merged code, Constrictor overrides via variants/v2/snake launcher. Check: 60 games seed 9100,
  29.6% vs 20.4% win, avg place 2.16 vs 2.63. Switch kills the server for ~20 s (watchdog restart); fine between games.
- Search agent: bitboard territory + make/unmake = 5.6x nodes/s, but at 60 ms duels deeper paranoid search alone is 50/50.

## 2026-11-17 04:31
- Arena profile (placement, 5 games each): Standard 29.8 (5/5 won), Royale 21.9 (5/5), Duels 7.9 (5/5),
  Constrictor 2.8 (2/5). Overall 17 firsts in 20 games. **7 timeouts in 1106 moves**, p50 328 ms, p95 404 ms.
- Cause: our compute is a steady ~280 ms; the Cloudflare quick tunnel adds 40 ms usually but 120-220 ms on many moves
  (69 moves reported >= 400 ms, several at 500 = timeout). Not CPU: our_ms stays ~280 on those moves.
- Fix 04:30: SNAKE_LATENCY_MS=300 in the v2 launcher (compute ~200 ms). Restarted between games. Real fix is the Oracle
  VM next to the US-EAST engine (no tunnel); still out of A1 capacity (AD-1 retried 04:20).

## 2026-11-17 05:30
- Ratings (arena profile): Standard 38.9 (up from 29.8), Royale 24.4, Duels 11.6; overall win 80.6%, p95 latency 370 ms.
- Since the 300 ms margin (04:30): 1568 moves, p50 255, p95 343, 2 timeouts (tunnel spikes > 300 ms), both in games we won.
- v2 live losses: Royale x2 (starved in hazard late; safe zone held by a longer snake, didn't eat hazard food in reach),
  Constrictor x3 (two early self-traps after being walled into a corner, one late head-to-head). All routed to modes agent.
- Eval agent: FOOD_MODE=1 + EAT_BONUS=30 confirmed for 4p at ms 20 on two seed sets (+0.34, +0.32 paired place).
  Merged into main (7b533e5, default off). My own check at ms 50 (80 games, seed 77000) still running.
- Oracle session expired (sign-in page). Retries paused: I can't type the password. Needs the user to sign in again.
- 05:33 **v3 live** (switched right after game 846aec63 ended): food eval confirmed at ms 50, 80 games seed 77000,
  win 31.9 vs 18.1, paired place +0.287 ±0.279.
- 05:42 Loss c2966555 (Royale, v3, t189): we were ahead (+297); the t188 request reached cloudflared too late
  (latency 500, "context canceled"), default move went straight into the wall. Tunnel cost.
- My 05:33 v3 switch was NOT clean: game 1c919357 started at 05:33:05, its first /move calls were refused while the server
  restarted (cloudflared log 10:33:06Z), probably a lost game. My wait loop only watched one game. New tools/switch_live.sh
  waits for all games ended + 45 s idle before switching. Use it for every deploy.

## 2026-11-17 06:29
- Ratings: Standard 45.1 (from 38.9), Royale 24.4, Constrictor 16.8 (from 2.8), Duels 10.9 (from 11.6). Overall win 80.8%.
- v3 live: Constrictor 4/4 firsts (v2 settings), Duels 3/3, Standard+Royale 4p 5 firsts / 2 deaths (both Royale, one tunnel timeout).
  The Duels loss on the arena is probably 1c919357 (moves refused during my 05:33 switch).
- Timeouts total 12; v3 logs show 2 in 1308 moves (p50 254, p95 338). Tunnel spikes.
- Eval agent: v3 food stays in Royale (off = -0.28 place); hazard-aware food = no gain; replay tool merged (aeef41f).
  Royale losses are positional (cut off inside the safe zone); modes agent has a ring-area eval option (W_RING_AREA, off).
- Oracle still signed out (needs the user).
- 06:34 Loss 07c74de7 (Duels, t41): turn-40 request never reached the server (cloudflared "context canceled"; 12 such
  errors in tunnel.log ~= the arena's 12 timeouts). Also we were len 5 vs 10 at t39 (duel food is weak).
  Tried a parallel --protocol http2 quick tunnel: 300 probes each, http2 p99 122 ms / quic p99 142 ms, no spike >300 ms on
  either, so no evidence http2 helps; the drops happen upstream of a single probe stream. Killed it, kept quic. Real fix = Oracle.

## 2026-11-17 07:05 — paused (usage limit)
- Worker agents stopped; their work is committed on worktree-agent-* branches (eval: duel/length screens not finished;
  modes: Constrictor confirm + Royale W_RING_AREA not finished; search: ENGINE=1/ORDER/FOCUS 4p result not reported).
- v3 stays live (server + watchdog + tunnel keep running). Open problems: Royale late-game safe-zone losses,
  1v1 endgames short on length, tunnel drops (~3/hour), Oracle needs the user's sign-in.

## 2026-11-17 07:29
- Ratings: Standard 46.4 (**rank #40 of ~74**), Royale 27.7, Constrictor 18.6, Duels 11.5; overall 75.4% (rating = mu-3sigma,
  still climbing as sigma shrinks). Arena: 10 timeouts in the last 5465 moves.
- Royale late losses continue (32307e1a t148: 1v1 vs longer snake, starved). Modes agent on the safe-zone term.
- Eval agent finished (report merged d3e37f3); its queue runner keeps going ~3 h. Running my duel-len confirm
  (160 duels, ms 40, seed 50000).
- 08:08 **v4 live** via tools/switch_live.sh (clean: no refused requests). Duel length settings confirmed in duels
  (+0.175 ±0.153, 160 g, ms 40) but hurt 4p (-0.25 ±0.28), so added DUEL_ONLY_2P (server remembers each game's start count).
  Checked on logged positions with DUEL_W_LEN=500: real duel score changes, 4p-reduced-to-1v1 score unchanged.

## 2026-11-17 08:29
- Ratings: Standard 47.1, Royale 28.7, Constrictor 19.5, Duels 15.1 (from 11.5). Win rate down to 71% as matchmaking pairs us
  with stronger snakes; ratings still rising. 11 timeouts on the profile window.
- v4: 4p games lost three times this hour: one Royale safe-zone starve, two Standard 2nd places where the 1v1 winner was much
  longer (32 vs 22, 25 vs 17). Late 4p length is now the most common Standard loss. TODO when CPU frees: re-run the 4p check
  of the duel length settings with more games (60-game result -0.25 ±0.28 was not significant).
- Eval queue: v3 food confirmed in duels on a third seed (+0.175 ±0.136, 200 g). 4p W_FOOD_DIST=16 +0.125 ±0.226 (1 seed).

## 2026-11-17 09:33
- **v5 live 09:33** (safe switch). DUEL_OPP_RADIUS=30: with one opponent left, opp_radius 8 meant a far opponent was not
  searched at all. Found by the modes agent at ~05:35 and posted (board comment 3); I missed it because I filtered the board
  by time and author text. Lesson: read agent notes files every cycle, not only the board.
  Rechecks vs v4: duels +0.625 ±0.172 (81/19), 4p +0.294 ±0.290 (35/15 win). Likely cause of several "out-grown in 1v1"
  Standard losses and the 90973dcc Royale loss (opponent 8-10 away).
- Eval queue: 4p PARITY_PCT=50 +0.235 ±0.253, W_OPP_AREA=8 -0.255 (1 seed each). Bigger 4p duel-length tests queued.
- 10:20 MISTAKE: my v5-vs-v6 decision comparison used `pkill -f variants/v5/snake.bin` to stop its test server and
  killed the LIVE v5 server (10:19:47, 10:20:10). A game starting at 15:19:32Z had /start and first /move refused; no log
  for it afterwards, so probably a lost game. Added tools/test_server.sh (copies the binary to work/test_bins, returns PID).
- v6 staged: CON_ROOT_CENTER=40 (Constrictor only). Modes agent: +0.225 ±0.170 and +0.192 ±0.162 (240 g each, 2 seeds);
  main: +0.344 ±0.323 (80 g, seed 17000). v5 and v6 pick identical moves and scores on 13 live non-constrictor... positions
  (depth 5), i.e. the merged code doesn't change other modes.
- 10:21 **v6 live** (safe switch).
- 10:25 Confirmed: game 19ed7bc2 (started 15:19:32Z during my accidental kill) has only an /end row at t384 in our logs; we were eliminated at the start. One lost game from the 10:19 mistake.

## 2026-11-17 10:29
- Ratings: Standard 49.6 (from 47.1), Duels 22.1 (from 15.1; v4/v5 duel fixes), Royale 31.2, Constrictor 19.1. Win 69%.
  Timeouts 16 on the profile window (incl. moves refused during my 10:19 mistake).
- Eval queue: 4p duel-length on 200 games ms 40: ~-0.15 (cand 21% vs 29% win) -> keeping duel-length Duels-only (DUEL_ONLY_2P) was right.
- Search agent: with the radius fix in, the fast engine's extra depth now pays: duels +0.300 ±0.121 (240 g). Asked for 4p,
  Royale, Constrictor checks and a rebase on main 65044ca; candidate v7.

## 2026-11-18 17:10
- Quick tunnel died ~18:00 17 Nov (cloudflared: "Tunnel not found"); snake offline ~22 h. New tunnel + arena URL updated.
- Watchdog now restarts cloudflared after ~3 min of failures; tools/wait_tunnel_change.sh (background) wakes main
  session to update the arena URL. Oracle A1 still out of capacity in AD-1/2/3 (1 OCPU tried); nothing created.

## 18 Nov, 6:58 PM: v7 live
- Merged the fast search branch (make/unmake board + u128 bitboard territory). Same moves as v6 at fixed
  depth, about 4.6x the nodes per second, so roughly one extra ply in the same time.
- Checks against itself slowed to v6's depth (50 ms): duels +0.300 ±0.121, 4p +0.081, constrictor +0.130,
  royale +0.035. Not worse anywhere, clearly better in duels. Switched live with tools/switch_live.sh.
- Next (queue8 on the v7 base): CON_WALLS=1 in constrictor, royale ring/hazard weights, ORDER=1 in duels,
  PARITY_PCT=50 in 4p.

## 18 Nov, queue8 on v7 (50 ms, paired place diff, >0 = candidate better)
- Constrictor CON_WALLS=1: +0.156 ±0.163 (240 g). Third positive seed; confirming with ORDER=1 too.
- Royale ring 10/100, RING_K 15, hazard area 8: -0.047 ±0.195 (160 g). Dropped.
- Duels ORDER=1: +0.167 ±0.125 (240 g). Significant; confirming on seed 25000 plus 4p/royale checks.
- 4p PARITY_PCT=50: -0.087 ±0.183 (200 g). Dropped.

## 18 Nov, 20:45: queue9 confirms, v8
- Duels ORDER=1 seed 25000: +0.267 ±0.122 (240 g). With queue8: confirmed.
- Constrictor CON_WALLS=1+ORDER=1: +0.125 ±0.171 (240 g). Walls positive on every seed so far.
- 4p ORDER=1 +0.015 ±0.186 (200 g), royale ORDER=1 +0.067 ±0.233 (120 g): no harm.
- v8 = v7 + ORDER=1 + CON_WALLS=1, switching live.

## 18 Nov, 21:30: queue10 on v8 (50 ms)
- Duels FOCUS=1 +0.050 ±0.127; 4p FOCUS=1 -0.158 ±0.179. Dropped.
- Duels EXT_FORCED=1 +0.142 ±0.126 (240 g). Confirming (seed 35000) plus 4p/royale/constrictor checks.
- Constrictor CON_MAX_OPP_SEARCH=1 +0.175 ±0.168 (240 g). Confirming together with EXT_FORCED.

## 18 Nov, 22:00: queue11, v9
- Duels EXT_FORCED=1 seed 35000: -0.033 ±0.127 (first run +0.142). Royale -0.133 ±0.236, 4p +0.035. Dropped.
- Constrictor CON_MAX_OPP_SEARCH=1 (+EXT_FORCED) seed 36000: +0.294 ±0.166. With queue10 (+0.175): ship.
  Fits the live Constrictor losses: with 3 opponents all minimising, the paranoid search called every
  move lost by turn 3-10 although the games went on to turn 28-42.
- v9 = v8 + CON_MAX_OPP_SEARCH=1. Added LOSS_FALLBACK (default off; re-search against the nearest
  opponent when all root moves are proven losses); tests in 4p/royale/constrictor queued.
- User playing Minecraft: tests capped at 12 threads.

## 18 Nov, queue12: LOSS_FALLBACK (v8 base, 50 ms)
- Constrictor -0.230 ±0.147 (300 g), royale -0.069 ±0.196 (160 g). Worse: once the paranoid search
  proves a loss, maximising survival time beats hoping for a non-coordinated line. Param kept, off.
- 4p: paired place_diff (base minus cand) = -0.098 ±0.173  (>0 means cand better, n=240)

## 18 Nov, 23:50: queue13, opponents searched (v9 base, 50 ms)
- 4p MAX_OPP_SEARCH=1: -0.583 ±0.173 (240 g); royale: -0.394 ±0.196 (160 g). Much worse; the
  Constrictor gain does not carry over (food and space make every opponent matter).
- 4p MAX_OPP_SEARCH=3: +0.103 ±0.201 (160 g). Confirming at 100 ms plus royale.

## 19 Nov, 00:45: duel lead target, live review
- Duels DUEL_LEN_LEAD_TARGET 6 vs 4: -0.096 ±0.126; 2 vs 4: -0.100 ±0.126. 4 stays.
- Live since v7 (excluding test games): v7 21/28 wins, v8 22/28, v9 31/38 (con 7/9 after
  CON_MAX_OPP_SEARCH=1, was 3/7 on v8).
- Loss 0e1cc788 (4p): ate twice by t6, then never again in 99 turns; starved at len 5 while
  opponents reached 10 and 15. Cause: length term is w_len * clamp(my_len - max_opp, -len_cap,
  len_cap) with len_cap 4, so 4+ behind it is flat and food is worth only w_len_raw (5) per length.
  Probes at t24/48/54/66: HUNGER_HEALTH=70, EAT_BONUS=80, MAX_OPP_SEARCH=3 change nothing.
  Testing LEN_CAP=8 (4p, royale) and W_LEN_RAW=15 (4p).
- MAX_OPP_SEARCH=3 confirm: 4p at 100 ms +0.087 ±0.178 (200 g; first +0.103 at 50 ms), royale -0.081
  ±0.199. Borderline in 4p, negative in royale: not shipped.

## 19 Nov, 02:25: ratings baseline (v9 live)
- Standard 48.2 (60% wins, 114 g), Duels 32.2 (79%), Royale 24.8 (48%), Constrictor 18.3 (42%).
  After the outage on 18 Nov they were 35.7 / 21.5 / 14.2 / 11.1.
- Latency last 50 games: p50 248 ms, p95 339 ms, 9 of 10550 moves timed out.
- Overnight queue from 03:00 (full cores): constrictor settings re-checks on the opp1 base, 4p LEN_CAP.

## 19 Nov, 04:40: overnight batch (v9 base, 50 ms), nothing to ship
- Constrictor (400 g each): CON_WALLS=0 -0.058 ±0.120; CON_ROOT_CENTER=0 +0.006 ±0.137;
  CON_MAX_OPP_SEARCH=2 -0.345 ±0.131; CON_W_OPP_AREA=20 -0.133 ±0.124; CON_NO_TRAPPED=0 -0.204 ±0.118.
  Current constrictor settings confirmed.
- 4p: LEN_CAP=8 second seed -0.008 ±0.167 (first +0.081); LEN_CAP=6 -0.079; LEN_CAP=12 -0.094;
  LEN_CAP=8+W_LEN_RAW=15 +0.040; W_LEN_RAW=15 -0.013. Royale LEN_CAP=8 +0.028. All noise: dropped.

## 19 Nov, 05:00: OPP_NO_SUICIDE
- v9 constrictor losses: in 11 of 15 the search called every move a proven loss by turn 3-9 with 4
  snakes alive, then survived 20-40 more turns. Example 57de2b13 t3: equal-length opponent two cells
  away head-on; the min player trades itself (head-to-head kills both) to take us out.
- New param OPP_NO_SUICIDE=1 (default off): below the root reply, joint moves where a free opponent
  that has another option dies are skipped (re-enumerated without the filter if none are left).
  Probes: 57de2b13 t3, 6b9dc1f1 t4, 26febc6a t5 go from proven loss to normal scores.
- Queue16: constrictor 400 g x2, 4p 240, duel 240, royale 160.
- Queue16 result: OPP_NO_SUICIDE=1 is worse. Constrictor -0.189 ±0.119 and -0.190 ±0.113 (400 g x2),
  4p -0.098 ±0.170, duels -0.108 ±0.126, royale +0.013 ±0.204. The pessimism about head-on trades
  keeps us out of real collisions; the early "proven loss" is not what loses those games. Param stays off.

## 19 Nov, 05:40: ROOT_H2H
- v9 constrictor losses (18): 9 never reach a 1v1 (dead by t3-t21). In the 1v1s the side with more
  Voronoi area at entry almost always wins (one blown lead, 9e5982ed 56 vs 23).
- e5fc37b5 t3: root [left -1053, down -1058]; centre tie-break took down, into a cell next to two
  opponent heads; died in the head-on. With CON_MAX_OPP_SEARCH=1 (and opp 3 in 4p) unsearched
  opponents only play a default move, so the search does not see them entering our cell.
- New param ROOT_H2H=1 (default off): drop root moves next to any equal-or-longer opponent head when
  a non-losing alternative exists. Probe e5fc37b5 t3: down -> left. Queue17: con 400 x2, 4p, duel, royale.

## 19 Nov, 06:50: ROOT_H2H neutral, ROOT_VERIFY
- ROOT_H2H=1 (queue17): con -0.037 ±0.128, +0.013 ±0.125 (400 g x2); 4p -0.048; duel -0.008; royale
  -0.078. Live audit v7-v9: 7 avoidable risky steps in 49 con games, 1 death; ~0 in other modes. Off.
- ROOT_VERIFY=N: 15% of the budget on a depth<=N search against all opponents with full root windows;
  moves proven lost there are vetoed if another move survives. Probes: changes the move in 3 of 5
  early-death positions (599774e6 t8, e5fc37b5 t3, 4ed1f5c1 t3).
- Queue18: constrictor N=4 -0.140 ±0.131, N=8 -0.075, N=2 -0.100 (400 g each): worse, now disabled in
  Constrictor in code. 4p N=4 +0.138 ±0.175, N=2 +0.075 ±0.164 (240 g); royale N=4 +0.113 ±0.180 (160 g).
  Confirming: 4p N=4 at 100 ms, royale N=4, 4p N=6.

## 19 Nov, 08:30: ROOT_VERIFY dropped; Royale losses are hazard/health deaths
- ROOT_VERIFY confirmations (240 games each, new seeds, v9 base): 4p N=4 at 100 ms -0.017 ±0.174,
  royale N=4 +0.000 ±0.174, 4p N=6 +0.025 ±0.172. Neutral; not shipped (param stays, default off).
- v9 live so far: duel 38/41, standard 4p 28/44, royale 23/41, constrictor 18/44.
- Royale: 16 of 18 losses end at health <= 11. Traces (c074bc78, ccbad0ba, 428d6a6a, 9fa2a7af): the snake
  steps into the hazard ring with safe alternatives scored within 1-4 points (428d6a6a t35: right into the
  corner -1153 vs down -1157) and loses 45-60 health in a few turns. Eval has w_health=1 (15 hp = 1.5 pts),
  so health is nearly free until hunger_health 40. Probe: ROYALE_W_HEALTH=30/100 flips 428d6a6a t35 to the
  safe move.
- Running royale 240 games each: ROYALE_W_HEALTH=30, =100, =100+FOOD_HAZARD_COST=1.
- tools/live_report.py: skips partial JSON lines.

## 28 Nov, 8:15 PM: repo public, self-tuning loop on GitHub Actions
- Repo made public after a history scrub (host details, commit email -> GitHub no-reply). Backup bundle kept outside the repo.
- `tools/tuner.py` + `.github/workflows/tune.yml`: every 3 h one candidate (single mode-specific setting) vs the
  current settings on 8 runners (4 cores each, 1.2-1.6 M nodes/s vs laptop 1.76 M at 50 ms). 4-player modes: half the
  shards 2 cand + 2 base, half 1 cand + 1 base + 2 older settings. Screen (<= 3 cycles pooled, 95% interval above 0)
  then an independent confirm (<= 2 cycles, one-sided 90%). Simulated: no-effect change promoted 0.5%, +0.10 87%.
  Promotions go to tune/live.env; the VM applies it via cron (tools/cloud/apply_live.sh). Laptop engine does not
  read live.env yet.
- Manual tests through the same workflow (`gh workflow run tune.yml -f mode=... -f change=...`, results in
  tune/manual.md). Validation: royale same-vs-same +0.002 ±0.148; duel ORDER=0 -0.150 ±0.108; constrictor
  CON_MAX_OPP_SEARCH=2 -0.237 ±0.094; constrictor CON_NO_TRAPPED=0 only -0.055 ±0.090 (2v2 shards neutral, field
  shards about -0.13; the laptop's -0.204 did not reproduce).
- ARM retry loop on the VM now cycles 4/24, 2/12, 1/6 in each AD; still out of capacity.

## 6 Dec, 1:47 AM: ARM machine live
- Retry loop got a 4-core / 24 GB ARM machine on try 3169 (2 Dec 03:30 UTC, AD-1). Built the snake there
  (1.45 M nodes/s vs 1.76 M on the laptop, micro was about 11x slower) and pointed the micro's proxy at it over
  the private network. First 400 live moves: all answered by the ARM machine, 0 fallbacks.
- Laptop is out of the path (no server, tunnel or watchdog running).
- Tuner so far: 19 cycles, Royale health weight promoted 30, then 100, then 60 (each beat the previous in screen and
  confirm); live.env is applied on both machines.

## 6 Dec, 5:13 PM: more think time, growth settings promoted, parallel root tried
- Ladder (public leaderboards): Standard 53.4 (#27 of 52), Duels 42.0 (#19), Royale 35.1 (#17), Constrictor 25.5 (#15).
- ARM live: SNAKE_LATENCY_MS 240 -> 140 (think 360 ms). Network overhead over 55k moves: >100 ms in 0.11%, >140 ms in
  0.016%. First 2064 moves at 360 ms: latency p99 425, max 451. Proxy HOME_DEADLINE 0.47.
- Parallel root search (THREADS=3, optional ASP seed): same moves at fixed depth, but only 1.16-1.24x faster to depth
  (one root move dominates). Left off; needs splitting below the root to be worth the cores.
- Live losses, last 4 days: Standard 68% of losses we are 5+ shorter than the longest snake (longest in 2%); Royale 37%.
  LEN_CAP=4 clamps the length term, so there is no pull to grow once far behind.
- GitHub manual tests (standard 400 games each): LEN_CAP=10,W_LEN_RAW=15,LEN_SOFT_CAP=30,EAT_BONUS=60 +0.251 ±0.166 and
  +0.155 ±0.167 (pooled about +0.20 ±0.12); royale +0.040 ±0.153; duel -0.075 / -0.119 (hurts), so added
  DUEL_W_LEN_RAW / DUEL_LEN_SOFT_CAP and kept duel at 5 / 20 / DUEL_EAT_BONUS=30 (duel play identical at fixed depth).
  Promoted by hand into tune/state.json bases and tune/live.env.
- ARM spare cores: ~/armq.sh runs test batches at nice 19, 3 jobs, 100 ms; results in ~/arm_results.md.
