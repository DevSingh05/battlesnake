#!/usr/bin/env python3
"""Unattended parameter tuner (run by .github/workflows/tune.yml).

One cycle = one candidate (a single changed parameter in one game mode) played against the current
settings for that mode. Results are pooled over up to MAX_ROUNDS cycles; a candidate is promoted only
when the pooled paired placement difference is positive with its 95% interval above zero.

  tools/tuner.py plan            -> prints the cycle as JSON (and writes it to $GITHUB_OUTPUT)
  tools/tuner.py judge DIR       -> reads DIR/**/*.txt arena outputs, updates tune/state.json,
                                    tune/log.md and (on promotion) tune/live.env

State lives in tune/state.json. Only mode-specific parameters are tuned, so a promotion in one mode
cannot change play in another; tune/live.env is the union of all modes' settings.
"""
import glob, json, os, re, sys, time

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
STATE = os.path.join(ROOT, "tune", "state.json")
LOG = os.path.join(ROOT, "tune", "log.md")
LIVE = os.path.join(ROOT, "tune", "live.env")

V9 = ("CON_NO_TRAPPED=1,CON_W_OPP_AREA=10,CON_W_OPP_AREA_SUM=3,FOOD_MODE=1,EAT_BONUS=30,DUEL_LEN_CAP=10,"
      "DUEL_W_LEN=80,DUEL_LEN_LEAD_TARGET=4,DUEL_ONLY_2P=1,DUEL_OPP_RADIUS=30,CON_ROOT_CENTER=40,ORDER=1,"
      "CON_WALLS=1,CON_MAX_OPP_SEARCH=1")

# mode -> arena flags, games per shard
MODES = {
    "royale": {"args": ["--players", "4", "--mode", "royale"], "games": 60},
    "duel": {"args": ["--players", "2"], "games": 40},
    "constrictor": {"args": ["--players", "4", "--mode", "constrictor"], "games": 120},
}
ROTATION = ["royale", "duel", "royale", "constrictor"]
SHARDS = 8
MAX_ROUNDS = 3

# mode -> [(KEY, effective default when unset, first values to try)]
SPACE = {
    "royale": [
        ("ROYALE_W_HEALTH", 1, [30, 100, 60]),
        ("W_IN_HAZARD", 40, [120, 250]),
        ("FOOD_HAZARD_COST", 0, [1]),
        ("W_HAZARD_AREA", 3, [8, 1]),
        ("ROYALE_HUNGER_HEALTH", 40, [65, 85]),
        ("ROYALE_EAT_BONUS", 30, [60, 0]),
        ("W_RING_AREA", 0, [5]),
        ("W_RING_HEAD", 0, [50]),
    ],
    "duel": [
        ("DUEL_HUNGER_HEALTH", 40, [60, 25]),
        ("DUEL_W_LEN", 80, [120, 50]),
        ("DUEL_EAT_BONUS", 30, [60, 0]),
        ("DUEL_W_OPP_AREA", 0, [5, 10]),
        ("DUEL_LEN_CAP", 10, [14, 7]),
    ],
    "constrictor": [
        ("CON_W_OPP_AREA", 10, [15, 6]),
        ("CON_W_OPP_AREA_SUM", 3, [6, 1]),
        ("CON_ROOT_CENTER", 40, [80, 20]),
        ("W_CON_CENTER", 0, [3, 8]),
        ("CON_REACH_CAP", 0, [20]),
    ],
}


def to_dict(s):
    return dict(kv.split("=") for kv in s.split(",") if kv)


def to_str(d):
    return ",".join(f"{k}={v}" for k, v in d.items())


def load():
    if os.path.exists(STATE):
        return json.load(open(STATE))
    return {"base": {m: V9 for m in MODES}, "rot": 0, "tried": {m: [] for m in MODES},
            "pending": None, "seed": 500000, "cycle": 0}


def save(st):
    os.makedirs(os.path.dirname(STATE), exist_ok=True)
    json.dump(st, open(STATE, "w"), indent=1)
    open(STATE, "a").write("\n")


def next_candidate(st, mode):
    base = to_dict(st["base"][mode])
    tried = set(st["tried"][mode])
    for key, default, values in SPACE[mode]:
        cur = int(base.get(key, default))
        for v in values:
            if v != cur and f"{key}={v}" not in tried:
                return key, v
    # second pass: steps around the current value
    for key, default, _ in SPACE[mode]:
        cur = int(base.get(key, default))
        for v in (round(cur * 1.4), round(cur * 0.7)):
            if v != cur and v >= 0 and f"{key}={v}" not in tried:
                return key, v
    return None


def plan():
    st = load()
    p = st["pending"]
    if p is None:
        for i in range(len(ROTATION)):
            mode = ROTATION[(st["rot"] + i) % len(ROTATION)]
            c = next_candidate(st, mode)
            if c:
                st["rot"] = (st["rot"] + i + 1) % len(ROTATION)
                p = {"mode": mode, "key": c[0], "value": c[1], "rounds": 0, "n": 0, "sum": 0.0, "v": 0.0}
                break
        if p is None:
            out = {"skip": True}
            emit(out)
            return
        st["pending"] = p
    mode = p["mode"]
    base = to_dict(st["base"][mode])
    cand = dict(base)
    cand[p["key"]] = p["value"]
    seeds = [st["seed"] + 1000 * i for i in range(SHARDS)]
    st["seed"] += 1000 * SHARDS
    save(st)
    emit({"skip": False, "mode": mode, "args": " ".join(MODES[mode]["args"]), "games": MODES[mode]["games"],
          "cand": to_str(cand), "base": to_str(base), "seeds": seeds, "what": f"{p['key']}={p['value']}"})


def emit(out):
    print(json.dumps(out))
    gh = os.environ.get("GITHUB_OUTPUT")
    if gh:
        with open(gh, "a") as f:
            f.write("plan=" + json.dumps(out) + "\n")


def judge(d):
    st = load()
    p = st["pending"]
    if p is None:
        print("nothing pending")
        return
    n = 0
    for f in glob.glob(os.path.join(d, "**", "*.txt"), recursive=True):
        m = re.search(r"paired place_diff .* = ([+-][0-9.]+) ±([0-9.]+) .*n=(\d+)", open(f).read())
        if not m:
            continue
        diff, half, k = float(m.group(1)), float(m.group(2)), int(m.group(3))
        p["n"] += k
        p["sum"] += diff * k
        p["v"] += (half * k) ** 2
        n += 1
    if n == 0:
        print("no shard results; candidate stays pending")
        return
    p["rounds"] += 1
    mean = p["sum"] / p["n"]
    half = p["v"] ** 0.5 / p["n"]
    mode, what = p["mode"], f"{p['key']}={p['value']}"
    if mean - half > 0:
        verdict = "PROMOTED"
    elif mean < 0.25 * half or p["rounds"] >= MAX_ROUNDS:
        verdict = "rejected"
    else:
        verdict = "needs more games"
    st["cycle"] += 1
    new = not os.path.exists(LOG)
    with open(LOG, "a") as f:
        if new:
            f.write("# Tuning log\n\nPaired placement difference, candidate vs current settings (>0 = candidate better), "
                    "95% interval.\n\n| When (UTC) | Mode | Change | Games | Diff | Verdict |\n|---|---|---|---|---|---|\n")
        f.write(f"| {time.strftime('%d %b %H:%M', time.gmtime())} | {mode} | {what} | {p['n']} | "
                f"{mean:+.3f} ±{half:.3f} | {verdict} |\n")
    if verdict != "needs more games":
        st["tried"][mode].append(what)
        st["pending"] = None
    if verdict == "PROMOTED":
        base = to_dict(st["base"][mode])
        base[p["key"]] = p["value"]
        st["base"][mode] = to_str(base)
        st["tried"][mode] = [what]
        live = {}
        for m in MODES:
            live.update(to_dict(st["base"][m]))
        open(LIVE, "w").write("".join(f"SNAKE_{k}={v}\n" for k, v in sorted(live.items())))
    save(st)
    print(f"{mode} {what}: {mean:+.3f} ±{half:.3f} over {p['n']} games -> {verdict}")


if __name__ == "__main__":
    if len(sys.argv) >= 2 and sys.argv[1] == "plan":
        plan()
    elif len(sys.argv) >= 3 and sys.argv[1] == "judge":
        judge(sys.argv[2])
    else:
        sys.exit(__doc__)
