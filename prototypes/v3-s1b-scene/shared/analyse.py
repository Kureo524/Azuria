"""Agrège les sorties du banc (resultats/bench/*.json) : médiane, minimum et maximum par configuration.

    python -I shared/analyse.py resultats/bench > resultats/synthese.md
"""
import glob
import json
import os
import re
import statistics
import sys
from collections import defaultdict

sys.stdout.reconfigure(encoding="utf-8")
folder = sys.argv[1]
runs = defaultdict(list)
for path in sorted(glob.glob(os.path.join(folder, "*.json"))):
    config = re.sub(r"-\d+\.json$", "", os.path.basename(path))
    with open(path, encoding="utf-8") as f:
        runs[config].append(json.load(f))

METRICS = [
    ("Exécutions", lambda d: 1, "sum"),
    ("Images observables", lambda d: int(d.get("frames_observable", d["frames_total"] > 0)), "min"),
    ("Mémoire privée, repos fermé (Mio)", lambda d: d["memory_idle_closed"]["private_mib"], "med"),
    ("Mémoire privée, fin (Mio)", lambda d: d["memory_end"]["private_mib"], "med"),
    ("Working set, fin (Mio)", lambda d: d["memory_end"]["working_set_mib"], "med"),
    ("CPU des 30 cycles (ms)", lambda d: d["cycles"]["cpu_ms"], "med"),
    ("CPU des cycles, % d'un cœur", lambda d: 100 * d["cycles"]["cpu_ms"] / d["cycles"]["wall_ms"], "med"),
    ("CPU repos fermé, 120 s (ms)", lambda d: d["idle_closed"]["cpu_ms"], "med"),
    ("Images, repos fermé", lambda d: d["idle_closed"]["frames"] if d.get("frames_observable") else None, "med"),
    ("CPU repos ouvert, 60 s (ms)", lambda d: d["idle_open"]["cpu_ms"], "med"),
    ("Images, repos ouvert", lambda d: d["idle_open"]["frames"] if d.get("frames_observable") else None, "med"),
    ("Intervalles d'animation, p50 (ms)", lambda d: d["animation_intervals"].get("p50_ms"), "med"),
    ("Intervalles d'animation, p95 (ms)", lambda d: d["animation_intervals"].get("p95_ms"), "med"),
    ("Intervalles d'animation, p99 (ms)", lambda d: d["animation_intervals"].get("p99_ms"), "med"),
    ("Intervalles d'animation, max (ms)", lambda d: d["animation_intervals"].get("max_ms"), "med"),
    ("Intervalles > 1,5 × budget (%)", lambda d: 100 * d["animation_intervals"].get("over_1_5x_budget", 0) / d["animation_intervals"]["count"] if d["animation_intervals"].get("count") else None, "med"),
    ("Latence action → image, p50 (ms)", lambda d: d["action_to_frame_latency"].get("p50_ms"), "med"),
    ("Latence action → image, p95 (ms)", lambda d: d["action_to_frame_latency"].get("p95_ms"), "med"),
    ("Actions sans image en 1 s", lambda d: d.get("actions_without_frame_within_1s") if d.get("frames_observable") else None, "med"),
]


def cell(values, how):
    values = [v for v in values if v is not None]
    if not values:
        return "n/m"
    if how == "sum":
        return str(sum(values))
    if how == "min":
        return "oui" if min(values) else "non"
    med = statistics.median(values)
    if len(values) == 1 or min(values) == max(values):
        return f"{med:.1f}"
    return f"{med:.1f} ({min(values):.1f}–{max(values):.1f})"


configs = sorted(runs)
print("| Mesure | " + " | ".join(configs) + " |")
print("|---|" + "---|" * len(configs))
for name, fn, how in METRICS:
    row = []
    for c in configs:
        vals = []
        for d in runs[c]:
            try:
                vals.append(fn(d))
            except (KeyError, ZeroDivisionError, TypeError):
                vals.append(None)
        row.append(cell(vals, how))
    print(f"| {name} | " + " | ".join(row) + " |")
print()
print("Médiane des exécutions, (min–max) entre parenthèses ; « n/m » : non mesurable avec cette configuration.")
