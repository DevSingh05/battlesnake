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
