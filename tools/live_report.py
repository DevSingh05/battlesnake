#!/usr/bin/env python3
"""Summarise live games logged by the server (replays/live/<build>/<game>.jsonl).

Run from /Users/devsingh/Developer/battlesnake:
    python3 tools/live_report.py [build ...]      # default: all builds
Per game: ruleset, snakes, our last turn, result, think time (avg/max ms), depth, and a guess at
how we died (from our last logged state + move).
"""
import json, sys, glob, os
from collections import defaultdict

ROOT = os.path.join(os.path.dirname(__file__), "..", "replays", "live")

DIRS = {"up": (0, 1), "down": (0, -1), "left": (-1, 0), "right": (1, 0)}


def death_guess(req, mv):
    you = req["you"]; b = req["board"]
    hx, hy = you["head"]["x"], you["head"]["y"]
    dx, dy = DIRS.get(mv, (0, 0))
    nx, ny = hx + dx, hy + dy
    if not (0 <= nx < b["width"] and 0 <= ny < b["height"]):
        return "wall"
    for s in b["snakes"]:
        body = [(c["x"], c["y"]) for c in s["body"]]
        if (nx, ny) in body[:-1]:
            return "self" if s["id"] == you["id"] else "body"
    for s in b["snakes"]:
        if s["id"] == you["id"]:
            continue
        sx, sy = s["head"]["x"], s["head"]["y"]
        if abs(sx - nx) + abs(sy - ny) == 1 and s["length"] >= you["length"]:
            return "head-to-head?"
    if you["health"] <= 1:
        return "starved"
    return "trapped/other"


def main():
    builds = sys.argv[1:] or sorted(os.listdir(ROOT)) if os.path.isdir(ROOT) else []
    tot = defaultdict(lambda: defaultdict(int))
    for build in builds:
        files = sorted(glob.glob(os.path.join(ROOT, build, "*.jsonl")), key=os.path.getmtime)
        print(f"== {build}: {len(files)} games")
        for f in files:
            rows = []
            for l in open(f):
                try:
                    if l.strip(): rows.append(json.loads(l))
                except ValueError:
                    pass
            moves = [r for r in rows if r["kind"] == "move"]
            end = next((r for r in rows if r["kind"] == "end"), None)
            if not moves:
                continue
            g = moves[0]["req"]["game"]
            rs = g["ruleset"]["name"]
            n = len(moves[0]["req"]["board"]["snakes"])
            ms = [m["out"].get("ms", 0) for m in moves]
            dp = [m["out"].get("depth", 0) for m in moves]
            last = moves[-1]
            if end is None:
                res = "running"
            elif end["out"].get("alive"):
                res = "WIN" if len(end["req"]["board"]["snakes"]) <= 1 else "alive@end"
            else:
                res = "died:" + death_guess(last["req"], last["out"].get("move"))
            end_turn = end["req"]["turn"] if end else last["req"]["turn"]
            print(f"  {os.path.basename(f)[:12]} {rs:<11} n={n} our_last_turn={last['req']['turn']:<4} game_end={end_turn:<4} "
                  f"{res:<22} ms avg={sum(ms)/len(ms):5.0f} max={max(ms):4d} depth avg={sum(dp)/len(dp):4.1f} "
                  f"lat={last['req']['you'].get('latency','')}")
            key = f"{rs}/{n}p"
            tot[key]["games"] += 1
            tot[key][res.split(':')[0] if res != 'running' else 'running'] += 1
    print("== totals")
    for k, v in tot.items():
        print(" ", k, dict(v))


if __name__ == "__main__":
    main()
