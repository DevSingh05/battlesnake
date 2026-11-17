# Agent log: rules correctness + modes (Royale / Duels / Constrictor)

Branch: worktree-agent-a59f3086abea057f0. Times US Eastern.

- 2026-11-17 03:16 Read STATUS, rules digest, board.rs, search/eval/arena, Go engine (standard.go,
  constrictor.go, royale.go, board.go, maps/standard.go, maps/royale.go, maps/empty.go, cli play.go).
- 03:20 Public arena API (arena.battlesnake.com/api/games/<id> and .../move-request?you=&turn=), ~1 req/s:
  - Standard + Duels: ruleset "standard", map "standard", foodSpawnChance 15, minimumFood 1,
    hazardDamagePerTurn 15 (no hazards), timeout 500, MaxTurns 5000.
  - Royale: **ruleset.name = "standard"**, **map = "royale"**, hazardDamagePerTurn 14, shrinkEveryNTurns 25,
    food 15%/min 1. Hazards at request turn T = floor(T/25) shrinks (verified: T24 0, T25 11, T49 11, T50 22).
    Side of each shrink comes from the game seed (unknown to us), so only the timing is predictable.
  - Constrictor: ruleset "constrictor", map "empty" (no food ever), foodSpawnChance 0, minimumFood 0.
    Arena stage order is feed -> modify_snakes.always_grow -> elimination (Go repo has grow AFTER elimination).
    Observed: turn0 len3, turn1 len3, turn2 len4, turn3 len5, health always 100.
- 03:24 board.rs pipeline matched the engine; split into stages. Fixes: from_api detects Royale by map
  (live Royale games were Mode::Standard), negative hazard damage heals, constrictor grow before eliminate
  (arena order). Arena: food spawn not adjacent to heads, start food for any n on 11x11, --mode royale with
  25-turn shrink + damage 14 (15 elsewhere). New sim.rs (setup/food/royale schedule). tests/rules.rs: 31 tests.
  Params (default off): RING_DAMAGE, CON_WALLS, DUEL_OPP_RADIUS. Commit e18e3af. Board comment 1 posted.
- 03:25 CPU budget from main: arena batches --jobs 1 under nice -n 10; tests with --test-threads=2.
- 03:30-04:00 Constrictor 4p, 120 games each, --ms 40, jobs 1 (win% / avg_place, cand vs base):
  CON_WALLS=1 21.5/2.59 vs 28.5/2.26 (worse); CON_W_OPP_AREA=10,SUM=3 22.4/2.20 vs 27.6/2.50 (mixed);
  CON_REACH_CAP=20 23.0/2.24 vs 27.0/2.10 (worse); CON_NO_TRAPPED=1 28.8/2.10 vs 21.3/2.26 (better);
  walls+notrap 25.8/2.42 vs 24.2/2.47 (even). Confirming notrap on 240 more games (seed 5000).
- 04:25 Confirm (240 games, seed 5000): notrap 26.1/2.12 vs 23.9/2.26; notrap+CON_W_OPP_AREA=10+SUM=3
  29.4/2.13 vs 20.6/2.59 (best). Live loss 27f34360: trapped penalty dominated root scores. Comment 2 posted.
  Running: duel DUEL_OPP_RADIUS=30, royale hunger 90/w_health 3, royale RING_DAMAGE=4 (120 games each).
- 04:30 main shipped v2 (con settings via env). Second live constrictor loss 3d83aa39: probe (new bin/probe.rs,
  280 ms) at t8: v2 picks left (depth 5); v2+CON_MAX_OPP_SEARCH=1 picks up (depth 10); walls+opp1 also up.
  Eval margins are tiny (up -1258 vs left -1259). Paused royale chain (SIGSTOP on its shell) after duel;
  testing CON_MAX_OPP_SEARCH=1 and CON_WALLS=1 on top of v2 (240 games, seed 7000).
- 05:35 DUEL: DUEL_OPP_RADIUS=30 vs base, 120 games: 85.8% vs 14.2% (place 1.14/1.86). Huge; confirming.
  Royale chain killed (base changes with v3). Board: by mistake my gh --edit-last overwrote the eval agent's
  newest comment (same account); restored it from GitHub's edit history within 30 s, and put my update in my
  own comment 2 by id. Lesson: never use --edit-last on the shared board.
- Royale live losses 1a814699 / 76216845 probed (t127-133, t166-172): moves forced, alternatives proven
  losses; the longer opponent held the safe zone. Hunger/w_health variants do not change those moves.
- 05:45 Constrictor v2+CON_MAX_OPP_SEARCH=1 vs v2, 240 games seed 7000: 26.2/2.34 vs 23.8/2.48 (small +).
  Live ad0c1582 t4: v2 (2 opps searched) calls the centre move a proven loss (two opponents ganging up)
  and goes to the edge; opp1 goes centre. Rebased on main (v3). Queued: royale v3 vs food off (60, seed 11000),
  royale v3+hunger90/w_health3 vs v3 (60), after con walls test.
- 06:30 Seed 8000 (240 games, base v2+v3 food): walls 28.4/21.6 (place +0.02), walls+opp1 28.2/21.8 (+0.12),
  opp1 22.4/27.6 (-0.05, drop). Duel confirm seed 9000 (60 games, v3 base): DUEL_OPP_RADIUS=30 85.0/15.0, +0.70.
  Comment 3 posted (ship DUEL_OPP_RADIUS=30, CON_WALLS=1). Added W_RING_AREA/W_RING_HEAD/RING_K (Royale ring
  eval). Running royale (60 games, seed 12000, base v3+duel radius): ring 5/50, W_HAZARD_AREA=8.
- 08:20 Royale 60 games seed 12000 (base v3+DUEL_OPP_RADIUS=30): W_RING_AREA=5,W_RING_HEAD=50 place -0.03 +-0.34;
  W_HAZARD_AREA=8 +0.08 +-0.34 (both noise). Probes on 7a28b682/a7b6f403: same moves. Running stronger combo
  (ring 10/100, RING_K 15, hazard area 8), 120 games seed 13000.
  Constrictor live 1f59305b, 9757c096: t0 'down' from (1,1) corner (tie with left) in 3 of 4 losses; central
  moves become coalition-proven losses by t4-t8. W_CON_CENTER (added, off) does not change those moves.
- 09:45 CON_ROOT_CENTER=40 vs v4-con (base incl. DUEL_OPP_RADIUS=30), 240 games: seed 14000 +0.225+-0.170,
  seed 15000 +0.192+-0.162 (confirmed). +CON_WALLS=1 seed 14000 +0.296+-0.162. Board comment 3 edited (by id).
  Main shipped DUEL_OPP_RADIUS=30 as v5. Running 4p Standard OPP_RADIUS 30 / 12 vs v5 (80 games, seed 16000).
