#!/usr/bin/env python3
"""Unattended parameter tuner (run by .github/workflows/tune.yml).

One cycle = one candidate (a single changed parameter in one game mode) played against the current
settings for that mode, on SHARDS runners. In 4-player modes half the shards are 2 candidates + 2
current, the other half 1 candidate + 1 current + 2 older "field" settings, so a change is not judged
only against copies of the same snake.

A candidate has to pass two independent stages before it is promoted:
  screen   up to SCREEN_ROUNDS cycles pooled; passes when the 95% interval of the paired placement
           difference is above zero; dropped early when the pooled mean is not clearly positive.
  confirm  counters reset, new seeds, up to CONFIRM_ROUNDS cycles pooled; promoted when the pooled
           mean is above zero at the one-sided 90% level (mean > 0.653 * half-width), else rejected.

  tools/tuner.py plan        -> prints the cycle as JSON (and writes it to $GITHUB_OUTPUT)
  tools/tuner.py judge DIR   -> reads DIR/**/*.txt arena outputs, updates tune/state.json,
                                tune/log.md and (on promotion) tune/live.env

Manual test (no state change, result goes to tune/manual.md): set TUNE_MANUAL_MODE to a mode name
and TUNE_MANUAL_CHANGE to "KEY=V,KEY=V" (empty = same settings on both sides, a noise check).

Only mode-specific parameters are tuned, so a promotion in one mode cannot change play in another;
tune/live.env is the union of all modes' settings.
"""
import glob, json, os, re, sys, time

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
TUNE = os.path.join(ROOT, "tune")
STATE = os.path.join(TUNE, "state.json")
LOG = os.path.join(TUNE, "log.md")
MANUAL = os.path.join(TUNE, "manual.md")
LIVE = os.path.join(TUNE, "live.env")
LAST = os.path.join(TUNE, "last.txt")

V9 = ("CON_NO_TRAPPED=1,CON_W_OPP_AREA=10,CON_W_OPP_AREA_SUM=3,FOOD_MODE=1,EAT_BONUS=30,DUEL_LEN_CAP=10,"
      "DUEL_W_LEN=80,DUEL_LEN_LEAD_TARGET=4,DUEL_ONLY_2P=1,DUEL_OPP_RADIUS=30,CON_ROOT_CENTER=40,ORDER=1,"
      "CON_WALLS=1,CON_MAX_OPP_SEARCH=1")
# Older settings used as field opponents in 4-player shards.
FIELD = ["old:FOOD_MODE=1,EAT_BONUS=30,CON_NO_TRAPPED=1", "plain:"]

# mode -> arena flags, games per shard, whether field shards are used
MODES = {
    "royale": {"args": ["--players", "4", "--mode", "royale"], "games": 60, "field": True},
    "duel": {"args": ["--players", "2"], "games": 40, "field": False},
    "constrictor": {"args": ["--players", "4", "--mode", "constrictor"], "games": 120, "field": True},
    "standard": {"args": ["--players", "4"], "games": 50, "field": True},  # manual tests only
}
TUNED = ["royale", "duel", "constrictor"]
ROTATION = ["royale", "duel", "royale", "constrictor"]
SHARDS = 8
SCREEN_ROUNDS = 3
CONFIRM_ROUNDS = 2
Z90 = 1.2816 / 1.96  # one-sided 90% as a fraction of the 95% half-width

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
    return {"base": {m: V9 for m in TUNED}, "rot": 0, "tried": {m: [] for m in TUNED},
            "pending": None, "seed": 500000, "cycle": 0}


def save(st):
    os.makedirs(TUNE, exist_ok=True)
    with open(STATE, "w") as f:
        json.dump(st, f, indent=1)
        f.write("\n")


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


def shards(mode, cand, base, seed0):
    out = []
    for i in range(SHARDS):
        argv = ["--games", str(MODES[mode]["games"])] + MODES[mode]["args"] + [
            "--seed", str(seed0 + 1000 * i), "--bot", "cand:" + cand, "--bot", "base:" + base]
        if MODES[mode]["field"] and i % 2 == 1:
            for f in FIELD:
                argv += ["--bot", f]
        out.append({"id": i, "argv": argv})
    return out


def manual():
    mode = os.environ.get("TUNE_MANUAL_MODE", "")
    if not mode:
        return None
    if mode not in MODES:
        sys.exit(f"unknown mode {mode}")
    return mode, os.environ.get("TUNE_MANUAL_CHANGE", "").strip()


def make_plan(st):
    """Returns the cycle and updates st in memory (pending candidate, seed counter)."""
    man = manual()
    if man:
        mode, change = man
        base = to_dict(st["base"].get(mode, V9))
        cand = dict(base)
        cand.update(to_dict(change))
        seed0 = 900000 + (int(time.time()) // 600 % 9000) * 10000 if "TUNE_SEED" not in os.environ else int(os.environ["TUNE_SEED"])
        return {"skip": False, "manual": True, "mode": mode, "what": change or "(same settings, noise check)",
                "seed0": seed0, "shards": shards(mode, to_str(cand), to_str(base), seed0)}
    p = st["pending"]
    if p is None:
        for i in range(len(ROTATION)):
            mode = ROTATION[(st["rot"] + i) % len(ROTATION)]
            c = next_candidate(st, mode)
            if c:
                st["rot"] = (st["rot"] + i + 1) % len(ROTATION)
                p = {"mode": mode, "key": c[0], "value": c[1], "stage": "screen", "rounds": 0,
                     "n": 0, "sum": 0.0, "v": 0.0}
                break
        if p is None:
            return {"skip": True, "shards": [{"id": 0, "argv": []}]}
        st["pending"] = p
    mode = p["mode"]
    base = to_dict(st["base"][mode])
    cand = dict(base)
    cand[p["key"]] = p["value"]
    seed0 = st["seed"]
    st["seed"] += 1000 * SHARDS
    return {"skip": False, "manual": False, "mode": mode, "what": f"{p['key']}={p['value']}", "stage": p["stage"],
            "shards": shards(mode, to_str(cand), to_str(base), seed0)}


def plan():
    out = make_plan(load())
    print(json.dumps(out))
    gh = os.environ.get("GITHUB_OUTPUT")
    if gh:
        with open(gh, "a") as f:
            f.write("plan=" + json.dumps(out) + "\n")


def read_results(d):
    n = tot = 0
    s = v = 0.0
    for f in glob.glob(os.path.join(d, "**", "*.txt"), recursive=True):
        m = re.search(r"paired place_diff .* = ([+-][0-9.]+) ±([0-9.]+) .*n=(\d+)", open(f).read())
        if not m:
            continue
        diff, half, k = float(m.group(1)), float(m.group(2)), int(m.group(3))
        tot += k
        s += diff * k
        v += (half * k) ** 2
        n += 1
    return n, tot, s, v


def row(path, header, line):
    new = not os.path.exists(path)
    os.makedirs(TUNE, exist_ok=True)
    with open(path, "a") as f:
        if new:
            f.write(header)
        f.write(line)


def judge(d):
    st = load()
    pl = make_plan(st)  # same state as the plan job saw -> same candidate and seeds
    if pl["skip"]:
        print("nothing to judge")
        return
    shards_ok, n, s, v = read_results(d)
    if shards_ok == 0:
        print("no shard results; nothing recorded")
        return
    now = time.strftime("%d %b %H:%M", time.gmtime())
    if pl["manual"]:
        mean, half = s / n, v ** 0.5 / n
        row(MANUAL, "# Manual tests\n\nCandidate vs current settings, paired placement difference (>0 = candidate "
            "better), 95% interval.\n\n| When (UTC) | Mode | Change | Games | Diff |\n|---|---|---|---|---|\n",
            f"| {now} | {pl['mode']} | {pl['what']} | {n} | {mean:+.3f} ±{half:.3f} |\n")
        msg = f"manual {pl['mode']} {pl['what']}: {mean:+.3f} ±{half:.3f} ({n} games)"
        open(LAST, "w").write(msg + "\n")
        print(msg)
        return
    p = st["pending"]
    p["n"] += n
    p["sum"] += s
    p["v"] += v
    p["rounds"] += 1
    mean = p["sum"] / p["n"]
    half = p["v"] ** 0.5 / p["n"]
    mode, what, stage = p["mode"], f"{p['key']}={p['value']}", p["stage"]
    games = p["n"]
    if stage == "screen":
        if mean - half > 0:
            verdict = "passed screen"
        elif mean < 0.25 * half or p["rounds"] >= SCREEN_ROUNDS:
            verdict = "rejected"
        else:
            verdict = "needs more games"
    else:
        if mean > Z90 * half and (p["rounds"] >= CONFIRM_ROUNDS or mean - half > 0):
            verdict = "PROMOTED"
        elif p["rounds"] >= CONFIRM_ROUNDS or mean < 0:
            verdict = "rejected"
        else:
            verdict = "needs more games"
    st["cycle"] += 1
    row(LOG, "# Tuning log\n\nPaired placement difference, candidate vs current settings (>0 = candidate better), "
        "95% interval, pooled over the rounds of a stage.\n\n| When (UTC) | Mode | Change | Stage | Games | Diff | "
        "Verdict |\n|---|---|---|---|---|---|---|\n",
        f"| {now} | {mode} | {what} | {stage} | {p['n']} | {mean:+.3f} ±{half:.3f} | {verdict} |\n")
    if verdict == "passed screen":
        p.update({"stage": "confirm", "rounds": 0, "n": 0, "sum": 0.0, "v": 0.0, "screen": f"{mean:+.3f} ±{half:.3f}"})
    elif verdict in ("rejected", "PROMOTED"):
        st["tried"][mode].append(what)
        st["pending"] = None
    if verdict == "PROMOTED":
        base = to_dict(st["base"][mode])
        base[p["key"]] = p["value"]
        st["base"][mode] = to_str(base)
        st["tried"][mode] = [what]
        live = {}
        for m in TUNED:
            live.update(to_dict(st["base"][m]))
        open(LIVE, "w").write("".join(f"SNAKE_{k}={v}\n" for k, v in sorted(live.items())))
    save(st)
    msg = f"{mode} {what} [{stage}]: {mean:+.3f} ±{half:.3f} ({games} games) -> {verdict}"
    open(LAST, "w").write(msg + "\n")
    print(msg)


if __name__ == "__main__":
    if len(sys.argv) >= 2 and sys.argv[1] == "plan":
        plan()
    elif len(sys.argv) >= 3 and sys.argv[1] == "judge":
        judge(sys.argv[2])
    else:
        sys.exit(__doc__)
