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
