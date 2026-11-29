# Tuning

Written by the tune workflow (`.github/workflows/tune.yml`, `tools/tuner.py`).

- `state.json`: current settings per mode, the candidate under test, what has been tried.
- `log.md`: one row per cycle.
- `live.env`: settings to run live (updated on each promotion).
