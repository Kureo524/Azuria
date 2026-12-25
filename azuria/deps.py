"""Vérifie les frontières de l'espace de travail (ADR-0001, §4). Code 1 et la liste des écarts si une règle est violée.

    python deps.py          (depuis le dossier azuria/)

Règles :
- `azuria-core` : **liste blanche**. Toute dépendance liée, même indirecte, doit figurer dans `CORE_ALLOWED`. Une
  nouvelle dépendance arrête la CI : on vérifie qu'elle n'apporte ni Qt ni Windows, puis on l'ajoute ici. Le job Linux de
  la CI le prouve aussi, en compilant et testant le cœur hors de Windows.
- `azuria-platform` : ni Qt ni cxx, même indirectement (liste noire par motif).
- `azuria-recovery` : de même ; le secours marche même si Qt manque.
- seul `azuria-bridge` dépend directement de `cxx`, `cxx-qt`, `cxx-qt-lib` ou `cxx-qt-build`.

Seules les dépendances liées à la cible Windows (`x86_64-pc-windows-msvc`) sont suivies : l'outillage de construction
d'une crate tierce (par exemple `cc` vers `windows-sys`) n'est pas une dépendance du code livré.
"""
import json
import re
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
sys.stderr.reconfigure(encoding="utf-8")

TARGET = "x86_64-pc-windows-msvc"
BRIDGE_ONLY = {"cxx", "cxx-qt", "cxx-qt-lib", "cxx-qt-build"}
CORE_ALLOWED = {"serde_json", "serde_core", "itoa", "memchr", "zmij", "unicode-normalization", "tinyvec"}
QT_OR_CXX = re.compile(r"(^|[-_])qt([-_]|$)|^qt|^cxx|qmetaobject|qttypes", re.I)


def linked(packages, nodes, start):
    """Crates liées dans le binaire à partir de `start` : dépendances normales, sans les macros procédurales."""
    todo, seen = [start], set()
    while todo:
        pid = todo.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]):
                if not any("proc-macro" in t["kind"] for t in packages[dep["pkg"]]["targets"]):
                    todo.append(dep["pkg"])
    return seen


def main():
    run = subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET],
                         capture_output=True, encoding="utf-8")
    if run.returncode:
        print(run.stderr, file=sys.stderr)
        return 1
    meta = json.loads(run.stdout)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    members = {packages[i]["name"]: i for i in meta["workspace_members"]}
    errors = []

    for member, pid in sorted(members.items()):
        direct = {packages[d["pkg"]]["name"] for d in nodes[pid]["deps"]}
        for name in sorted(direct & BRIDGE_ONLY):
            if member != "azuria-bridge":
                errors.append(f"{member} dépend directement de {name} : seul azuria-bridge le peut")

    core = {packages[p]["name"] for p in linked(packages, nodes, members["azuria-core"])} - {"azuria-core"}
    for name in sorted(core - CORE_ALLOWED):
        errors.append(f"azuria-core dépend de {name}, absent de CORE_ALLOWED (vérifier : ni Qt, ni Windows)")

    platform = {packages[p]["name"] for p in linked(packages, nodes, members["azuria-platform"])} - {"azuria-platform"}
    for name in sorted(n for n in platform if QT_OR_CXX.search(n)):
        errors.append(f"azuria-platform dépend de {name} : ni Qt ni cxx dans la plateforme")

    recovery = {packages[p]["name"] for p in linked(packages, nodes, members["azuria-recovery"])}
    for name in sorted(n for n in recovery if QT_OR_CXX.search(n)):
        errors.append(f"azuria-recovery dépend de {name} : le secours doit marcher sans Qt")

    for error in errors:
        print(f"deps.py : {error}", file=sys.stderr)
    if not errors:
        print(f"frontières respectées ({len(members)} crates, cœur : {', '.join(sorted(core)) or 'aucune dépendance'})")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
