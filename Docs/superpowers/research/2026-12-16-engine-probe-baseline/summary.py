"""Summarises repeated harness runs (CSV `dataset,pass,turn,kind,name,ms`).

Usage: python3 summary.py raw/*.csv > summary.csv

Files whose names differ only in `-runN` form one set of repeated runs (one file = one run);
sets are never added together. Per set, dataset, pass, turn class and row name it prints the
median and min-max over the runs of the per-run sum, with the probe call counts beside the
times. Turn classes stay separate: the play classes (ordinary, quarter_open, quarter_close,
year_open, year_close; `all_play` is their union), `opening` (the opening assignment, turn -1),
`startup_week` (prehistory weeks of a free-mode run) and `startup_total` (the definitions,
assignment, prehistory, arrival and startup segments). `share_pct` is the median per-run share of
the class total and is given for top-level rows only (labels without `/`; nested sub-timers would
count twice). Counters (`stat=count_sum`, `count_max_per_turn`) are per-turn values summed or
maximised over the class.
"""
import collections
import csv
import pathlib
import re
import statistics
import sys

PLAY = ["ordinary", "quarter_open", "quarter_close", "year_open", "year_close"]
SEGMENTS = {"definitions", "assignment", "prehistory", "arrival", "startup"}
ORDER = PLAY + ["all_play", "opening", "startup_week", "startup_total"]


class Run:
    """One CSV file: per (dataset, pass, class, name) sums of times, calls and counters."""

    def __init__(self, path):
        rows = list(csv.DictReader(path.open(encoding="utf-8-sig")))
        week_class = {}
        for r in rows:
            if r["name"] == "total" and r["kind"] in PLAY + ["init"]:
                key = (r["dataset"], r["pass"], int(r["turn"]))
                week_class[key] = "startup_week" if r["kind"] == "init" else r["kind"]
        self.time = collections.defaultdict(float)
        self.calls = collections.defaultdict(int)
        self.count_sum = collections.defaultdict(int)
        self.count_max = collections.defaultdict(int)
        self.turns = collections.defaultdict(set)
        for r in rows:
            turn = int(r["turn"])
            group = (r["dataset"], r["pass"])
            if r["kind"] in ("calls", "count"):
                cls = "opening" if turn < 0 else week_class.get(group + (turn,))
                for c in self.classes(cls):
                    key = group + (c, r["name"])
                    if r["kind"] == "calls":
                        self.calls[key] += int(r["ms"])
                    else:
                        self.count_sum[key] += int(r["ms"])
                        self.count_max[key] = max(self.count_max[key], int(r["ms"]))
                continue
            if turn < 0:
                cls = "opening"
            elif r["kind"] == "init":
                cls = "startup_total" if r["name"] in SEGMENTS else "startup_week"
            else:
                cls = r["kind"]
            for c in self.classes(cls):
                self.time[group + (c, r["name"])] += float(r["ms"])
                if r["name"] == "total" or c == "opening":
                    self.turns[group + (c,)].add(turn)

    @staticmethod
    def classes(cls):
        if cls is None:
            return []
        return [cls, "all_play"] if cls in PLAY else [cls]

    def share(self, key):
        """The row's share of its class total (top-level rows only)."""
        dataset, pass_, cls, name = key
        if "/" in name or name == "total" or cls == "startup_total":
            return None
        if not hasattr(self, "top"):
            self.top = collections.defaultdict(float)
            for (d, p, c, n), v in self.time.items():
                if "/" not in n and n != "total":
                    self.top[(d, p, c)] += v
        top = self.top[(dataset, pass_, cls)]
        return 100 * self.time[key] / top if top else None


def spread(values):
    values = [v for v in values if v is not None]
    if not values:
        return ["", "", ""]
    return [fmt(statistics.median(values)), fmt(min(values)), fmt(max(values))]


def fmt(v):
    return f"{v:.3f}" if isinstance(v, float) else str(v)


def summarise(name, runs, out):
    keys = sorted(
        {k for r in runs for k in r.time} | {k for r in runs for k in r.count_sum},
        key=lambda k: (k[0], k[1], ORDER.index(k[2]) if k[2] in ORDER else 99, k[3]),
    )
    for key in keys:
        dataset, pass_, cls, row = key
        turns = statistics.median(len(r.turns.get((dataset, pass_, cls), ())) for r in runs)
        head = [name, dataset, pass_, cls, f"{turns:g}", row, str(len(runs))]
        if any(key in r.time for r in runs):
            shares = [r.share(key) for r in runs]
            share = fmt(statistics.median(shares)) if None not in shares else ""
            calls = spread([r.calls.get(key) for r in runs])
            out.writerow(head + ["ms_sum"] + spread([r.time.get(key) for r in runs]) + [share] + calls)
        if any(key in r.count_sum for r in runs):
            blank = ["", "", "", ""]
            out.writerow(head + ["count_sum"] + spread([r.count_sum.get(key) for r in runs]) + blank)
            out.writerow(head + ["count_max_per_turn"] + spread([r.count_max.get(key) for r in runs]) + blank)


def main(paths):
    sets = collections.defaultdict(list)
    for p in map(pathlib.Path, paths):
        sets[re.sub(r"-run\d+$", "", p.stem)].append(p)
    out = csv.writer(sys.stdout, lineterminator="\n")
    out.writerow(["set", "dataset", "pass", "class", "turns", "name", "runs", "stat",
                  "median", "min", "max", "share_pct", "calls_median", "calls_min", "calls_max"])
    for name in sorted(sets):
        summarise(name, [Run(p) for p in sorted(sets[name])], out)


if __name__ == "__main__":
    main(sys.argv[1:])
