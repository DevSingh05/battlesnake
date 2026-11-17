# Eval tuning log (times US Eastern, from `date`)

Metric: `diff` = paired placement difference per game (mean place of base seats minus mean place
of candidate seats); positive = candidate better. 4p = 2 cand + 2 base seats per game. Raw results
for every batch are in notes/research/tune_log.csv (written by tools/tune.py).

## 2026-11-17 03:17
- Arena: added `--early-stop 1` (game ends once every survivor runs the same config; those
  survivors share the remaining places, unbiased since they are identical bots), tie-aware
  placement, and a paired placement-difference line with a 95% interval.
- New eval params, all default off: LEN_LEAD_TARGET (2 = old hunger rule), W_HEAD_DANGER,
  W_KILL_THREAT, W_EDGE, W_SOLO_TRAPPED, W_FOOD_OWNED, DUEL_W_OPP_AREA / DUEL_W_LEN /
  DUEL_LEN_CAP (-1 = off), W_AGGR + AGGR_LEAD.
- tools/tune.py: match / sweep / confirm / spsa drivers, one batch at a time, jobs <= 4.

## 2026-11-17 04:18
- CPU budget now: --jobs 2, nice -n 10 (tools/tune.py enforces). 4p, 100 games, ms 20 = ~19 min;
  duels 100 games ms 20 = ~9 min.
- Added from research notes (default off): FOOD_MODE=1 (own distance to nearest food incl. contested
  food + FOOD_CONTEST, empty board neutral, unreachable = FOOD_FAR), EAT_BONUS/EAT_DECAY_PCT (eat-early
  bonus in search), PARITY_PCT (checkerboard parity discount), DUEL_HUNGER_HEALTH, W_TAIL_CTRL.
- Rebased on main 2f2e9f8 (v2 rules). Standard/Duels on v2 = default params, so base = defaults.
- Screens (ms 20, 100 g, seed 1000; first three on the pre-rebase binary):
  FOOD_MODE=1: duel +0.12 ±0.20 (56%), 4p -0.09 ±0.26. FOOD_MODE=1,EAT_BONUS=30: duel +0.06 ±0.20.

## 2026-11-17 05:00
- FOOD_MODE=1,EAT_BONUS=30, 4p: seed 1000 (100 g, ms 20) diff +0.34 ±0.24, win 32.0/18.0%;
  seed 50000 (160 g, ms 20) diff +0.316 ±0.198, win 29.7/20.3%, place 2.34/2.66. Confirmed on 2 seeds.
  Sent to main. Duel confirm, ms-40 spot check, eat-only ablation queued.

## 2026-11-17 06:00
- Merged main (v3 live = FOOD_MODE=1,EAT_BONUS=30). New base for tests = that.
- Added FOOD_HAZARD_COST (FOOD_MODE=1 only: food distance = health cost via Dijkstra, hazard steps
  cost hazard damage (+ ring damage), stepping onto food takes none) and ROYALE_FOOD_MODE /
  ROYALE_EAT_BONUS overrides in Params::for_game (-1 = inherit). New bin `replay` re-searches logged
  live positions (BOARD=1 prints the board).
- Live Royale losses re-searched (200 ms): 76216845 t165-175 and 1a814699 t125-143 pick the same
  moves with and without FOOD_HAZARD_COST (and with HUNGER_HEALTH=90). Both are positional: the
  opponent cuts us off inside the shrinking zone (scores already -3000 / proven loss at depth 8-10),
  and we are pushed into hazard with high health. The food term is not what loses these.
- Royale arena batches for FOOD_HAZARD_COST and ROYALE_FOOD_MODE=0 queued.
- ms-40 spot check, seed 70000, 100 g, 4p: FOOD_MODE=1,EAT_BONUS=30 win 31.0/19.0%, diff +0.345 ±0.242 (3rd seed set, holds at 40 ms).
- Royale 4p (100 g, ms 20, base v3): +FOOD_HAZARD_COST=1 diff -0.105 ±0.257; ROYALE_FOOD_MODE=0,
  ROYALE_EAT_BONUS=0 diff -0.280 ±0.249. Keep v3 food in Royale; hazard cost not useful.

## 2026-11-17 06:50
- 4p vs v3 base (100 g, ms 20, seed 1000): W_HEAD_DANGER=60 +0.150 ±0.237; W_KILL_THREAT=30
  -0.050 ±0.253. Duel: DUEL_W_OPP_AREA=10 -0.100 ±0.196.
- Live duel 07c74de7 (fell to length 5 vs 10 by t39): replay shows root scores tied across moves
  (t4: up/right/down all -139). Food at the centre is equidistant at equal length; the paranoid
  search scores a mutual head-on as a LOSS, so every line ends with the opponent eating and we never
  contest. Weight changes (W_FOOD_DIST 20/30, W_LEN 150, LEN_LEAD_TARGET 4) do not change a single
  move in t1-20. Also found: FOOD_MODE=1 scores an empty board as 0 distance, so the opponent eating
  the last food removes our food penalty.
- Added (default off): FOOD_EMPTY_DIST, DUEL_W_FOOD_DIST / DUEL_EAT_BONUS / DUEL_LEN_LEAD_TARGET
  (root-level for_game, 2 alive), DUEL_DRAW + DUEL_DRAW_SCORE (mutual elimination in a 1v1 search
  scores DUEL_DRAW_SCORE instead of LOSS). With DUEL_DRAW_SCORE=0 the replay contests the centre
  food at t3-5. Duel screens queued.
- Duel vs v3: EAT_BONUS=60 +0.100 ±0.196; DUEL_DRAW_SCORE=0 seed 1000 +0.240 ±0.191 but seed 50000
  (160 g) +0.050 ±0.155, so not confirmed; DUEL_DRAW_SCORE=-150 -0.020 ±0.197.
- Live 4p loss 09370921: SmartyRat out-grew us from turn 20 on (21 vs 15 at t191); live search depth
  in 4p is only 4-6 at ~200 ms. Length screens (LEN_CAP=8,LEN_LEAD_TARGET=4; duel-only caps) queued.
- Duel vs v3: DUEL_LEN_CAP=10,DUEL_W_LEN=80,DUEL_LEN_LEAD_TARGET=4 seed 1000 (100 g) +0.280 ±0.189, win 64/36%. Confirm on seed 50000 queued (work/queue.txt, runner work/runner.sh, results in work/run.log + notes/research/tune_log.csv).
