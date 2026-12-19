"""Budgets M1 à M8 : médianes, extrêmes et écarts appariés (même tour), à partir de resultats/bench.

    python compare.py > resultats/budgets.md
"""
import json
import statistics as st
import sys

sys.stdout.reconfigure(encoding="utf-8")
RUNS = range(1, 11)
load = lambda who, i: json.load(open(f"resultats/bench/{who}-{i}.json", encoding="utf-8"))
runs = {who: [load(who, i) for i in RUNS] for who in ("hybrid", "cpp")}
other = json.load(open("resultats/m7-m8.json", encoding="utf-8"))["median"]
SERIES = [
    ("M1", "Mémoire privée, repos fermé (Mio)", lambda d: d["memory_idle_closed"]["private_mib"], lambda h, c: h <= c + 10, "≤ réf. + 10"),
    ("M1", "Mémoire privée, fin (Mio)", lambda d: d["memory_end"]["private_mib"], lambda h, c: h <= c + 10, "≤ réf. + 10"),
    ("M3", "CPU repos fermé, 120 s (ms)", lambda d: d["idle_closed"]["cpu_ms"], lambda h, c: h <= 600 and h <= c + 300, "≤ 600 et ≤ réf. + 300"),
    ("M4", "Intervalle d'animation p95 (ms)", lambda d: d["animation_intervals"]["p95_ms"], lambda h, c: h <= c * 1.1, "≤ réf. + 10 %"),
    ("M4", "Intervalle d'animation p99 (ms)", lambda d: d["animation_intervals"]["p99_ms"], lambda h, c: h <= c * 1.1, "≤ réf. + 10 %"),
    ("M5", "Latence interne p95 (ms)", lambda d: d["action_to_frame_latency"]["p95_ms"], lambda h, c: h <= c + 3, "≤ réf. + 3"),
    ("M8", "Images, repos ouvert 60 s", lambda d: d["idle_open"]["frames"], lambda h, c: h <= c * 1.05, "≤ réf. + 5 %"),
    ("info", "CPU des 30 cycles (ms)", lambda d: d["cycles"]["cpu_ms"], None, "publié, sans budget"),
    ("info", "CPU repos ouvert, 60 s (ms)", lambda d: d["idle_open"]["cpu_ms"], None, "publié, sans budget"),
]
print("| # | Mesure (10 exécutions chacun) | C++ : médiane (min – max) | Hybride : médiane (min – max) | Écart apparié : médiane (min ; max) | Budget | |")
print("|---|---|---|---|---|---|---|")
ok = True
for tag, name, get, rule, budget in SERIES:
    h, c = ([get(d) for d in runs[w]] for w in ("hybrid", "cpp"))
    gap = [a - b for a, b in zip(h, c)]
    cell = lambda v: f"{st.median(v):.1f} ({min(v):.1f} – {max(v):.1f})"
    good = rule(st.median(h), st.median(c)) if rule else None
    ok &= good is not False
    print(f"| {tag} | {name} | {cell(c)} | {cell(h)} | {st.median(gap):+.2f} ({min(gap):+.2f} ; {max(gap):+.2f}) | {budget} | {'—' if good is None else '✅' if good else '❌'} |")
idle = [d["idle_closed"]["frames"] for d in runs["hybrid"]]
missed = [d["actions_without_frame_within_1s"] for d in runs["hybrid"]]
ok &= not any(idle) and not any(missed)
worst = lambda get: max(get(d) for d in runs["cpp"])
print(f"| M2 | Images au repos fermé, 120 s | {worst(lambda d: d['idle_closed']['frames'])} au pire | {max(idle)} au pire | | 0 à chaque exécution | {'❌' if any(idle) else '✅'} |")
print(f"| M5 | Actions sans image en 1 s | {worst(lambda d: d['actions_without_frame_within_1s'])} au pire | {max(missed)} au pire | | 0 | {'❌' if any(missed) else '✅'} |")
sizes = {w: json.load(open(f"resultats/taille-{w}.json", encoding="utf-8-sig"))["mib"] for w in ("hybrid", "cpp")}
ok &= sizes["hybrid"] <= sizes["cpp"] + 10
print(f"| M6 | Taille livrée (Mio) | {sizes['cpp']:.1f} | {sizes['hybrid']:.1f} | {sizes['hybrid'] - sizes['cpp']:+.1f} | ≤ réf. + 10 | {'✅' if sizes['hybrid'] <= sizes['cpp'] + 10 else '❌'} |")
for tag, name, key, limit, unit in [("M7", "Recompilation, cœur", "rebuild-core", 30, "s"), ("M7", "Recompilation, QML", "rebuild-qml", 15, "s")]:
    h, c = other[key + "-hybrid"], other[key + "-cpp"]
    ok &= h <= limit
    print(f"| {tag} | {name} ({unit}, médiane de 5) | {c} | {h} | {h - c:+.2f} | ≤ {limit} | {'✅' if h <= limit else '❌'} |")
h, c = other["start-hybrid"], other["start-cpp"]
ok &= h <= c + 100
print(f"| M8 | Démarrage à chaud (ms, médiane de 10) | {c} | {h} | {h - c:+.1f} | ≤ réf. + 100 | {'✅' if h <= c + 100 else '❌'} |")
print(f"\n**{'Tous les budgets sont tenus.' if ok else 'Au moins un budget est dépassé.'}**")
sys.exit(0 if ok else 1)
