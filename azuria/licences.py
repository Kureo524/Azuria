"""Inventaire des licences du paquet d'Azuria. Une licence ou un fichier inconnu arrête le script (code 1).

    python licences.py dist/azuria > dist/azuria/LICENCES.md      (depuis le dossier azuria/, QT_ROOT défini)

Les crates viennent de `Cargo.lock` (cargo metadata), les fichiers du dossier livré. Chaque fichier Qt livré doit être
identique, octet pour octet, à celui de l'installation officielle de Qt : sinon, il est refusé.
"""
import hashlib
import json
import os
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
ROOT_CRATE = "azuria-app"
ALLOWED = {"MIT", "Apache-2.0", "Zlib", "Unlicense", "Unicode-3.0", "BSD-3-Clause"}
# Modules Qt réservés à la GPL ou à la licence commerciale : leur présence arrête le script.
QT_GPL = ("Charts", "DataVis", "VirtualKeyboard", "Lottie", "NetworkAuth", "Graphs", "Quick3DPhysics")


def fail(message):
    print(f"licences.py : {message}", file=sys.stderr)
    sys.exit(1)


def cargo_metadata():
    run = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
        capture_output=True, encoding="utf-8")
    if run.returncode:
        fail(f"cargo metadata a échoué : {run.stderr.strip()}")
    return json.loads(run.stdout)


def closure(packages, nodes, root, build):
    """Crates liées dans l'exécutable ; avec `build`, aussi celles qui ne servent qu'à le construire."""
    todo, seen = [root], set()
    kinds = (None, "build") if build else (None,)
    while todo:
        i = todo.pop()
        if i in seen or (not build and any("proc-macro" in t["kind"] for t in packages[i]["targets"])):
            continue
        seen.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] in kinds for k in d["dep_kinds"])]
    return seen


def keep(expr):
    """Licence retenue : MIT quand elle est proposée ; un « AND » garde toutes ses parties."""
    if not expr:
        fail("crate sans licence déclarée")
    parts = []
    for part in expr.replace("(", "").replace(")", "").split(" AND "):
        options = [o.strip() for o in part.replace("/", " OR ").split(" OR ")]
        chosen = "MIT" if "MIT" in options else options[0]
        if chosen not in ALLOWED:
            fail(f"licence à examiner : {expr}")
        parts.append(chosen)
    return " et ".join(parts)


def sha(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def official_qt(qt):
    """Fichiers de l'installation officielle de Qt, par nom : un fichier livré est de Qt s'il y est, à l'octet près."""
    found = {}
    for top in ("bin", "plugins", "qml"):
        for base, _, files in os.walk(os.path.join(qt, top)):
            for f in files:
                found.setdefault(f, []).append(os.path.join(base, f))
    return found


# Fichiers propres au projet ou au runtime Microsoft. Tout le reste doit venir de Qt.
RULES = [
    ("azuria.exe", "Azuria", "à décider (réserve R12)", "exécutable", "crates ci-dessus"),
    ("versions.txt", "Versions de construction", "propre au projet", "fichier", "aucune"),
    ("LICENCES.md", "Ce fichier", "propre au projet", "fichier", "aucune"),
    ("msvcp", "Runtime Microsoft Visual C++ 14.44", "redistribuable Microsoft", "DLL", "fichiers inchangés, à côté de l'application"),
    ("vcruntime", "Runtime Microsoft Visual C++ 14.44", "redistribuable Microsoft", "DLL", "fichiers inchangés, à côté de l'application"),
]
QT_RULE = ("", "Qt 6.10.3", "LGPL-3.0", "DLL et plugins, **liaison dynamique**",
           "licence et avis joints, source de Qt 6.10.3 proposée, DLL remplaçables par l'utilisateur")


def main(dist):
    qt = os.environ.get("QT_ROOT") or fail("QT_ROOT absent (voir local.env.example)")
    meta = cargo_metadata()
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = next((i for i, p in packages.items() if p["name"] == ROOT_CRATE), None) or fail(f"crate {ROOT_CRATE} absent")
    linked = closure(packages, nodes, root, False)
    tools = closure(packages, nodes, root, True) - linked
    external = lambda ids: sorted((packages[i] for i in ids if packages[i]["source"]), key=lambda p: (p["name"], p["version"]))

    out = ["# Licences du paquet d'Azuria", "",
           "Produit par `azuria/licences.py` à partir de `Cargo.lock` et du dossier livré. Une licence inconnue fait échouer le script.", "",
           "## Crates liées dans l'exécutable (liaison statique)", "",
           "| Crate | Version | Licence déclarée | Retenue |", "|---|---|---|---|"]
    out += [f"| {p['name']} | {p['version']} | {p['license']} | {keep(p['license'])} |" for p in external(linked)]
    out += ["", "Bibliothèque standard de Rust 1.100.1 : MIT OR Apache-2.0, retenue MIT, liée dans l'exécutable.",
            "Obligation : joindre les textes et mentions de copyright (MIT, Apache-2.0, Zlib, Unicode) dans les notices.", "",
            "### Crates de construction (absentes du paquet)", "",
            "| Crate | Version | Licence déclarée | Retenue |", "|---|---|---|---|"]
    out += [f"| {p['name']} | {p['version']} | {p['license']} | {keep(p['license'])} |" for p in external(tools)]

    official = official_qt(qt)
    groups = {}
    for base, _, files in os.walk(dist):
        for f in files:
            full = os.path.join(base, f)
            path = os.path.relpath(full, dist).replace("\\", "/")
            rule = next((r for r in RULES if path.startswith(r[0])), QT_RULE)
            if rule is QT_RULE and not any(sha(full) == sha(o) for o in official.get(f, ())):
                fail(f"fichier inconnu, absent de l'installation officielle de Qt : {path}")
            groups.setdefault(rule, []).append(path)
    qt_dlls = sorted(os.path.basename(p) for p in groups.get(QT_RULE, []) if p.endswith(".dll"))
    gpl = [p for p in qt_dlls if any(x in p for x in QT_GPL)]
    if gpl:
        fail(f"module Qt sous GPL ou commercial : {gpl}")

    out += ["", "## Fichiers livrés", "", "| Composant | Fichiers | Licence | Liaison | Obligations |", "|---|---|---|---|---|"]
    out += [f"| {r[1]} | {len(groups[r])} | {r[2]} | {r[3]} | {r[4]} |" for r in RULES + [QT_RULE] if r in groups]
    out += ["", f"DLL et plugins Qt ({len(qt_dlls)}) : {', '.join(qt_dlls)}.", "",
            "Chaque fichier Qt livré est identique, par empreinte SHA-256, à celui de l'installation officielle de Qt 6.10.3.",
            "Aucun module Qt réservé à la GPL ou à la licence commerciale n'est présent.",
            "Reste à faire avant toute release : le dossier de notices complet, et le choix de la licence du dépôt (R12)."]
    print("\n".join(out))


if __name__ == "__main__":
    if len(sys.argv) != 2 or not os.path.isdir(sys.argv[1]):
        fail("usage : python licences.py DOSSIER_LIVRÉ")
    main(sys.argv[1])
