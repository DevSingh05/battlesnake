# Search speed / strength experiments (agent_search)

Times US Eastern. Bench = `snake/target/release/bench` over 117 fixed positions (bench/positions.txt,
self-play positions, 2-4 snakes), 280 ms each, single thread.

## 2026-11-17 03:15 baseline (v1 engine, ENGINE=0)
- 280 ms: avg depth 7.02, 0.82 M nodes/s.
- Profile: eval/territory ~68%, slice contains (cell_blocked_next, collisions) ~9%, malloc/free ~6%.

## 03:20 board refactor (ring-buffer bodies, occupancy counts, make/unmake, neighbour table)
- Fixed depth 5 and 6: identical move, score and node count on all 117 positions vs v1.
- 280 ms: avg depth 7.24, 1.13 M nodes/s.

## 03:24 u128 bitboard territory (boards <= 128 cells; scalar BFS kept for bigger boards)
- Only change in semantics: 3+ snakes tying on a cell at the same distance -> strictly longest wins
  (v1 was BFS-order dependent). Fixed depth 5/6: same move on all 117 positions; score differs on 3 / 1.
- 280 ms: avg depth 8.30, 4.60 M nodes/s (5.6x v1).

## 03:33 search options (all params, default off)
- ORDER=1 (our killer per ply + killer/history ordering of opponent moves): fixed depth 6 gives the same
  move and score on all 117 positions with 2.7x fewer nodes (16.3M -> 6.0M). 280 ms: avg depth 8.94.
- FOCUS=1 at 100 ms: avg depth 9.56 (vs 8.35 ORDER only); EXT=2: 8.02; SMART_DEFAULT=1: 8.32.
- Tried root-move threading (first move alone, rest in parallel, shared alpha): 3 threads 8.35 -> 8.40
  depth at 100 ms. The first move dominates once ordering works, so no gain. Reverted (not committed).
- Transposition table: not built. With simultaneous moves a state includes the whole body, so two
  move orders only transpose after more plies than the snake is long; a TT would only help ordering,
  which killers/history already give (honey_badger measured no extra savings from a TT either).
- EXT_FORCED=1: single-safe-move plies don't count (shares the EXT budget).

## 04:06 arena: ENGINE=1 (fast board+bitboard eval, no ordering) vs ENGINE=0 (v1), duels, 60 ms
- 160 games: 50.0% ± 7.7 each (avg place 1.50 / 1.50). The 5x speed did NOT show up as wins in duels.
- Sanity: at fixed depth 3 (5 s budget) new vs v1 replays the exact same games as v1 vs v1 (same turn
  counts and winners on 6 seeds), so decisions are identical; only depth differs.
- So in duels at this level extra depth of the paranoid search is not buying much. Next: measure depth
  scaling directly (MAX_DEPTH caps) and the 4-player result.
- Arena now prints per-game lines with ARENA_VERBOSE=1.

## 04:40 rebased onto main v2 (2f2e9f8): re-done on main's board instead of the ring-buffer board
- main's board.rs (Vec bodies, rule stages, tests/rules.rs with struct literals) is kept as the single
  rules implementation. The ring-buffer board lives on branch `search-ringbuffer-v1` (not merged).
- Added on top of main: `State::advance_undo`/`undo` (snapshot of len/tail/health/alive/food, then the
  normal `advance`, so the rules stay in one place; no allocation in steady state), `Ctx::prepare()`
  (neighbour table + u128 masks, built on the search's own ctx copy), bitboard territory used when the
  ctx is prepared (walls mode supported), a per-node blocked-next bitboard in search, and a bitset
  pre-check in eliminate_stage (same result, fewer scans). tests/fast.rs: undo round trip and
  advance_undo == advance on 100k random turns (all modes, hazards incl. negative damage), bitboard
  territory == scalar BFS on 60k positions (exact with <= 2 snakes; 3-way ties may differ).
- Bench (117 positions, 280 ms; arena batch running in parallel, so absolute numbers are a bit low):
  main v2: avg depth 7.07, 0.86 M nodes/s. This branch, default params: 7.76 / 2.4 M.
  ORDER=1: 9.04 / 3.6 M. Fixed depth 6: same move on all 117 positions as main, 3.5x faster.

## 04:32 deadline
- Clock checked every 64 nodes at every max node (leaves included; before: every 256th node and only at
  interior nodes). Bench at 200 ms with ORDER+FOCUS: max move time 200.0 ms over 117 positions, so the
  search itself stops on time; live overshoots are from outside the search (scheduling / load).
- Queue restarted at --ms 55 (live is now ~200 ms compute): c1 ORDER+FOCUS vs base (same build),
  c2 ORDER+FOCUS vs TIME_PCT=29 (base at about v2's speed), c3 ORDER vs base, c4 EXT=2 duel.

## 05:48 results so far, rebased on main v3 (food eval)
- c1 (v2 eval, before rebase), 4p, 55 ms, 160 games: ORDER=1,FOCUS=1 vs base (same fast build):
  win 28.1% ± 4.9 vs 21.9% ± 4.5, avg place 2.47 vs 2.53. Leaning positive, not conclusive.
- Rebased on main dfcbadb (v3). Bitboard territory now also computes food_owned, area_even,
  tails_owned and food_d0 (solo BFS) exactly; tests/fast.rs checks all fields vs the scalar BFS.
  Eat-bonus ported to the make/unmake search.
- Bench with v3 settings (FOOD_MODE=1,EAT_BONUS=30), 200 ms: main v3 6.60 depth / 0.67 M nodes/s
  (max move 211 ms); this branch 7.80 / 3.37 M (max 200.0 ms); +ORDER 8.74; +ORDER+FOCUS 9.98.
  Fixed depth 6: same move as main v3 on all 117 positions, 4.6x faster.
- Queue3 (jobs 3, 55 ms): d2 ORDER+FOCUS vs v3 at main's speed (TIME_PCT=20); d1 ORDER+FOCUS vs
  base (same build); d3 ORDER vs base; d4 duel ORDER vs TIME_PCT=20.

## 07:30 d2 result, rebase on main dadde43, queue5
- d2 (4p, 55 ms, 200 games, v3 eval): new = ORDER+FOCUS at full speed vs v3live = same build at
  TIME_PCT=20 (matches main v3 depth: bench at 40 ms gives avg depth 6.60, same as main at 200 ms):
  win 28.5% ± 4.4 vs 21.5% ± 4.0, avg place 2.44 vs 2.56, paired place diff +0.110 ± 0.182.
  Positive but not significant on its own. (Other queue3 runs were lost in the pause.)
- Rebased on main dadde43 (hazard-aware food cost: on hazard boards with FOOD_HAZARD_COST=1 the
  eval uses the scalar BFS, everything else the bitboard).
- Queue5 at 50 ms, jobs 3: e1 400 games ship test (as d2), e2 ORDER+FOCUS vs base same speed,
  e3 duel ORDER vs TIME_PCT=20.

## 08:45 e1 ship test: neutral
- e1 (4p, 50 ms, 400 games, v3 eval): new = ORDER+FOCUS full speed vs v3live = TIME_PCT=20 (v3's
  depth): win 26.4% ± 3.1 vs 23.6% ± 2.9, avg place 2.50 vs 2.50, paired place diff -0.007 ± 0.129.
  Pooled with d2 (600 games): about +0.03 place, i.e. no measurable gain in self-play 4p.
- Reading: 5x speed (+1.2 ply) plus ordering (+1 ply) plus focus does not change 4p self-play results
  at this eval. Depth is not what limits the bot right now; the speed is still useful headroom
  (eval terms, MCTS) and the search now always returns on time.

## 09:45 e2: ORDER+FOCUS vs base at equal speed: neutral
- e2 (4p, 50 ms, 240 games, v3 eval, both full speed): win 25.0% vs 25.0%, avg place 2.53 vs 2.47,
  paired place diff -0.062 ± 0.154. With c1 (v2 eval, +0.06 place) the focus/ordering effect is
  within noise either way. Not recommended as a default yet.

## 10:05 rebased on main f31522c (v5)
- Rebased; duel_draw merged into the make/unmake search. Fixed depth 6 with v5 settings
  (FOOD_MODE=1,EAT_BONUS=30,DUEL_OPP_RADIUS=30): same move as main on all 117 positions, 4.6x faster.
- Queue6 (duels, 50 ms, 240 games each, v5 base): g1 speed only (default params) vs TIME_PCT=20,
  g2 ORDER vs base at equal speed.

## 10:40 g1: speed alone wins duels on the v5 base
- g1 (duels, 50 ms, 240 games, v5 settings incl. DUEL_OPP_RADIUS=30): branch default params at full
  speed vs same build at TIME_PCT=20 (v5's depth): win 65.0% ± 6.0 vs 35.0%, paired place diff
  +0.300 ± 0.121. Clear gain. (The earlier 50/50 duel test was with opp_radius 8, where a far
  opponent was not searched at all, so extra depth bought little.)

## 11:20 rebased on main 65044ca (v6 eval + modes)
- Ported: ring_area (bitboard bb_ring; ring condition incl. W_RING_AREA), con_root_center tail.
  Params::set (main) was missing food_hazard_cost, royale_food_mode, royale_eat_bonus,
  food_empty_dist, duel_w_food_dist, duel_eat_bonus, duel_len_lead_target, duel_draw,
  duel_draw_score, duel_only_2p: the arena panicked on those keys. Added them (plus mine).
- All tests pass (rules 32, eval_features 2, fast 2; fast now also checks ring_area with a ring set).
- Fixed depth 6 vs main 65044ca, v5 settings and v5 + DUEL_W_LEN=80,DUEL_LEN_CAP=10: same move on
  all 117 positions (4.6x faster). Bench 200 ms with v6 settings: max move time 200.0 ms.
- g2 (duel ORDER vs base) was stopped to make room for the v7 checks.
- Queue7 (jobs 3, 50 ms): speed-only vs TIME_PCT=20 in 4p standard (160), constrictor (100), royale (100).
