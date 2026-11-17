#!/usr/bin/env python3
"""Parameter tuning driver for the local arena (snake/target/release/arena).

Runs candidate-vs-base matches strictly one batch at a time and appends every result to a
CSV log so sweeps can be resumed and compared later.

Examples (run from the repo root, after `cargo build --release` in snake/):
  # one match
  tools/tune.py match --cand W_AREA=12 --games 160
  # one-parameter sweep (each value vs base), 4 players
  tools/tune.py sweep --param W_AREA --values 6,8,12,14 --games 120
  # confirm a candidate on a fresh seed set, both 4p and duels
  tools/tune.py confirm --cand W_AREA=12,LEN_CAP=6 --games 160 --seed 50000
  # SPSA over several params (each iteration = one +/- match)
  tools/tune.py spsa --params W_AREA=10:2,W_OPP_AREA=4:1,W_LEN=60:15 --iters 20 --games 60

Metric: the arena's paired placement difference (per game: mean place of base seats minus
mean place of candidate seats). Positive = candidate better. For 2 players it equals
2*(win% - 50%) when there are no draws.
"""
import argparse, csv, datetime, os, random, re, subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ARENA = os.path.join(ROOT, "snake", "target", "release", "arena")
LOG = os.path.join(ROOT, "notes", "research", "tune_log.csv")
FIELDS = ["time", "label", "cand", "base", "players", "games", "ms", "seed", "cand_win", "cand_ci",
          "cand_place", "base_win", "base_place", "diff", "diff_ci", "secs"]


def run_match(cand, base="", games=160, players=4, ms=40, seed=1000, jobs=3, early=True, label="", mode="standard"):
    # Shared machine: at most 3 jobs, low priority.
    cmd = ["nice", "-n", "10", ARENA, "--games", str(games), "--jobs", str(min(jobs, 3)), "--ms", str(ms),
           "--players", str(players), "--seed", str(seed), "--early-stop", "1" if early else "0", "--mode", mode,
           "--bot", "cand:" + cand, "--bot", "base:" + base]
    out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
    res = {"cand": cand, "base": base, "games": games, "players": players, "ms": ms, "seed": seed}
    if mode != "standard":
        label = f"{label} [{mode}]"
    for line in out.splitlines():
        m = re.match(r"(\S+)\s+seats=(\d+)\s+win%=\s*([\d.]+) ±\s*([\d.]+)\s+avg_place=([\d.]+)", line)
        if m:
            k = m.group(1)
            res[k + "_win"] = float(m.group(3))
            res[k + "_ci"] = float(m.group(4))
            res[k + "_place"] = float(m.group(5))
        m = re.match(r"paired place_diff .* = ([+-][\d.]+) ±([\d.]+)", line)
        if m:
            res["diff"] = float(m.group(1))
            res["diff_ci"] = float(m.group(2))
        m = re.match(r"games=.*elapsed=([\d.]+)s", line)
        if m:
            res["secs"] = float(m.group(1))
    res["time"] = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
    res["label"] = label
    os.makedirs(os.path.dirname(LOG), exist_ok=True)
    new = not os.path.exists(LOG)
    with open(LOG, "a", newline="") as f:
        w = csv.DictWriter(f, fieldnames=FIELDS, extrasaction="ignore")
        if new:
            w.writeheader()
        w.writerow(res)
    print(f"[{res['time']}] {label} cand={cand or '(base)'} base={base or '(base)'} p={players} g={games} "
          f"ms={ms} seed={seed}: win {res.get('cand_win', 0):.1f}% vs {res.get('base_win', 0):.1f}% "
          f"(±{res.get('cand_ci', 0):.1f}) place {res.get('cand_place', 0):.2f} vs "
          f"{res.get('base_place', 0):.2f}  diff {res.get('diff', 0):+.3f} ±{res.get('diff_ci', 0):.3f}"
          f"  [{res.get('secs', 0):.0f}s]", flush=True)
    return res


def parse_kv(s):
    return dict(kv.split("=") for kv in s.split(",") if kv)


def fmt_kv(d):
    return ",".join(f"{k}={v}" for k, v in d.items())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["match", "sweep", "confirm", "spsa"])
    ap.add_argument("--cand", default="")
    ap.add_argument("--base", default="")
    ap.add_argument("--param")
    ap.add_argument("--values")
    ap.add_argument("--params")
    ap.add_argument("--iters", type=int, default=20)
    ap.add_argument("--games", type=int, default=160)
    ap.add_argument("--players", type=int, default=4)
    ap.add_argument("--ms", type=int, default=40)
    ap.add_argument("--seed", type=int, default=1000)
    ap.add_argument("--no-early", action="store_true")
    ap.add_argument("--label", default="")
    ap.add_argument("--mode", default="standard")
    a = ap.parse_args()
    early = not a.no_early
    common = dict(games=a.games, ms=a.ms, seed=a.seed, early=early, mode=a.mode)

    if a.cmd == "match":
        run_match(a.cand, a.base, players=a.players, label=a.label or "match", **common)
    elif a.cmd == "confirm":
        for players in (4, 2):
            run_match(a.cand, a.base, players=players, label=a.label or "confirm", **common)
    elif a.cmd == "sweep":
        extra = parse_kv(a.cand)
        rows = []
        for v in a.values.split(","):
            c = dict(extra)
            c[a.param] = v
            rows.append((v, run_match(fmt_kv(c), a.base, players=a.players,
                                      label=a.label or f"sweep {a.param}", **common)))
        print(f"\nsweep {a.param} (p={a.players}, g={a.games}, seed={a.seed}):")
        for v, r in rows:
            print(f"  {a.param}={v:>6}: diff {r.get('diff', 0):+.3f} ±{r.get('diff_ci', 0):.3f}  "
                  f"win {r.get('cand_win', 0):.1f}%  place {r.get('cand_place', 0):.2f}")
    elif a.cmd == "spsa":
        # theta: name -> value, with perturbation step. Each iteration plays theta+d*step vs
        # theta-d*step and moves theta along the measured placement gradient.
        spec = [x.split("=") for x in a.params.split(",")]
        theta = {k: float(v.split(":")[0]) for k, v in spec}
        step = {k: float(v.split(":")[1]) for k, v in spec}
        rng = random.Random(a.seed)
        for it in range(a.iters):
            delta = {k: rng.choice((-1, 1)) for k in theta}
            plus = {k: str(int(round(theta[k] + delta[k] * step[k]))) for k in theta}
            minus = {k: str(int(round(theta[k] - delta[k] * step[k]))) for k in theta}
            r = run_match(fmt_kv(plus), fmt_kv(minus), players=a.players, label=f"spsa it{it}",
                          games=a.games, ms=a.ms, seed=a.seed + 1000 * it, early=early, mode=a.mode)
            g = r.get("diff", 0.0)
            lr = 1.0 / (1 + it / 10) ** 0.6
            for k in theta:
                theta[k] += lr * g * 4 * delta[k] * step[k]
            print(f"  theta after it{it}: " + ", ".join(f"{k}={theta[k]:.1f}" for k in theta), flush=True)


if __name__ == "__main__":
    main()
