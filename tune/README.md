# Tuning

Written by the tune workflow (`.github/workflows/tune.yml`, `tools/tuner.py`).

- `state.json`: current settings per mode, the candidate under test, what has been tried.
- `log.md`: one row per cycle.
- `live.env`: settings to run live (updated on each promotion).
tune/last.txt is the last cycle's one-line result (also used as the commit message).
