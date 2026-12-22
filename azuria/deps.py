"""Vérifie les frontières de l'espace de travail (ADR-0001, §4). Code 1 et la liste des écarts si une règle est violée.

    python deps.py          (depuis le dossier azuria/)

Règles :
- `azuria-core` ne dépend, même indirectement, ni de Qt, ni de cxx, ni de Windows ;
- `azuria-platform` ne dépend, même indirectement, ni de Qt ni de cxx ;
- seul `azuria-bridge` dépend directement de `cxx`, `cxx-qt`, `cxx-qt-lib` ou `cxx-qt-build`.
"""
import json
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
sys.stderr.reconfigure(encoding="utf-8")

BRIDGE_ONLY = {"cxx", "cxx-qt", "cxx-qt-lib", "cxx-qt-build"}
FORBIDDEN = {
    "azuria-core": lambda name: name.startswith(("cxx", "qt-", "windows")) or "qt" in name.split("-"),
    "azuria-platform": lambda name: name.startswith(("cxx", "qt-")) or "qt" in name.split("-"),
}


def main():
    run = subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1"], capture_output=True, encoding="utf-8")
    if run.returncode:
        print(run.stderr, file=sys.stderr)
        return 1
    meta = json.loads(run.stdout)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    members = {packages[i]["name"]: i for i in meta["workspace_members"]}
    errors = []

    for member, pid in members.items():
        direct = {packages[d["pkg"]]["name"] for d in nodes[pid]["deps"]}
        for name in sorted(direct & BRIDGE_ONLY):
            if member != "azuria-bridge":
                errors.append(f"{member} dépend directement de {name} : seul azuria-bridge le peut")

    for member, forbidden in FORBIDDEN.items():
        todo, seen = [members[member]], set()
        while todo:
            pid = todo.pop()
            if pid in seen:
                continue
            seen.add(pid)
            todo += [d["pkg"] for d in nodes[pid]["deps"] if any(k["kind"] in (None, "build") for k in d["dep_kinds"])]
        for name in sorted({packages[p]["name"] for p in seen} - {member}):
            if forbidden(name):
                errors.append(f"{member} dépend de {name}")

    for error in errors:
        print(f"deps.py : {error}", file=sys.stderr)
    if not errors:
        print(f"frontières respectées ({len(members)} crates)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
