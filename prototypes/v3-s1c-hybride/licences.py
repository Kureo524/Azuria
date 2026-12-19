"""Inventaire E8 : tout ce que contient le paquet hybride, avec sa licence. Une licence inconnue arrête le script.

    python licences.py dist/hybrid > LICENCES.md
"""
import hashlib
import json
import os
import struct
import subprocess
import sys

sys.stdout.reconfigure(encoding="utf-8")
QT = os.environ.get("QT_ROOT", "C:/Qt/6.10.3/msvc2022_64")
ALLOWED = {"MIT", "Apache-2.0", "Zlib", "Unlicense", "Unicode-3.0", "BSD-3-Clause"}
meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
    capture_output=True, check=True, encoding="utf-8").stdout)
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
root = next(i for i, p in packages.items() if p["name"] == "s1c-app")


def closure(build):
    """Crates liées dans l'exécutable ; avec `build`, aussi celles qui ne servent qu'à le construire."""
    todo, seen = [root], set()
    while todo:
        i = todo.pop()
        if i in seen or (not build and any("proc-macro" in t["kind"] for t in packages[i]["targets"])):
            continue
        seen.add(i)
        kinds = (None, "build") if build else (None,)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] in kinds for k in d["dep_kinds"])]
    return seen


seen = closure(False)
tools = closure(True) - seen


def sha(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def font_version(path):
    """Version écrite dans la police (table « name », identifiant 5)."""
    data = open(path, "rb").read()
    for t in range(struct.unpack(">H", data[4:6])[0]):
        tag, _, offset, _ = struct.unpack(">4sLLL", data[12 + 16 * t:28 + 16 * t])
        if tag == b"name":
            _, count, strings = struct.unpack(">HHH", data[offset:offset + 6])
            for n in range(count):
                platform, _, _, name, length, at = struct.unpack(">6H", data[offset + 6 + 12 * n:offset + 18 + 12 * n])
                if name == 5 and platform == 3:
                    start = offset + strings + at
                    return data[start:start + length].decode("utf-16-be")
    sys.exit(f"version introuvable : {path}")


# Tous les fichiers de l'installation officielle de Qt, par empreinte : un fichier livré est de Qt s'il y est, à l'octet près.
official = {}
for top in ("bin", "plugins", "qml"):
    for base, _, files in os.walk(os.path.join(QT, top)):
        for f in files:
            if f.endswith((".dll", ".qml", "qmldir", ".qmltypes")):
                official.setdefault(f, set()).add(os.path.join(base, f))


def keep(expr):
    """Licence retenue : MIT quand elle est proposée ; un « AND » garde toutes ses parties."""
    parts = []
    for part in expr.replace("(", "").replace(")", "").split(" AND "):
        options = [o.strip() for o in part.replace("/", " OR ").split(" OR ")]
        chosen = "MIT" if "MIT" in options else options[0]
        if chosen not in ALLOWED:
            sys.exit(f"licence à examiner : {expr}")
        parts.append(chosen)
    return " et ".join(parts)


print("# Licences du paquet hybride (E8)\n")
print("Produit par `licences.py` à partir de `Cargo.lock` et du dossier livré. Une licence inconnue fait échouer le script.\n")
print("## Crates liées dans l'exécutable (liaison statique)\n\n| Crate | Version | Licence déclarée | Retenue |\n|---|---|---|---|")
for p in sorted((packages[i] for i in seen if packages[i]["source"]), key=lambda p: p["name"]):
    if not p["license"]:
        sys.exit(f"sans licence : {p['name']}")
    print(f"| {p['name']} | {p['version']} | {p['license']} | {keep(p['license'])} |")
print("\nObligation : joindre les textes et mentions de copyright (MIT, Apache-2.0, Zlib, Unicode) dans les notices.\n")

RULES = [
    ("shared/fonts", f"Inter, {font_version(os.path.join(sys.argv[1], 'shared/fonts/Inter-Regular.ttf'))}", "OFL-1.1", "fichier de police", "joindre la licence (fait : `Inter-LICENSE.txt`), ne pas vendre la police seule"),
    ("shared", "Ressources d'Azuria (jetons, catalogue, icônes provisoires)", "propre au projet", "fichiers", "aucune"),
    ("msvcp", "Runtime Microsoft Visual C++ 14.44", "redistribuable Microsoft (REDIST)", "DLL", "fichiers inchangés, à côté de l'application"),
    ("vcruntime", "Runtime Microsoft Visual C++ 14.44", "redistribuable Microsoft (REDIST)", "DLL", "fichiers inchangés, à côté de l'application"),
    ("icuuc.dll", "ICU de Windows (copiée du système par windeployqt)", "composant Windows ; ICU : Unicode-3.0", "DLL", "**à retirer du paquet** : Windows 11 la fournit déjà"),
    ("s1c-hybrid.exe", "Azuria (ce spike)", "propre au projet", "exécutable", "voir les crates ci-dessus"),
    ("versions.txt", "Versions de construction", "propre au projet", "fichier", "aucune"),
    ("LICENCES.md", "Ce fichier", "propre au projet", "fichier", "aucune"),
    ("", "Qt 6.10.3 (modules et plugins Essentials)", "LGPL-3.0", "DLL et plugins, **liaison dynamique**",
     "licence et avis joints, source de Qt 6.10.3 proposée, DLL remplaçables par l'utilisateur, pas d'interdiction de rétro-ingénierie pour le débogage de Qt"),
]
groups = {}
for root, _, files in os.walk(sys.argv[1]):
    for f in files:
        path = os.path.relpath(os.path.join(root, f), sys.argv[1]).replace("\\", "/")
        rule = next(r for r in RULES if path.startswith(r[0]))
        full = os.path.join(root, f)
        if rule[0] == "" and not any(sha(full) == sha(o) for o in official.get(f, ())):
            sys.exit(f"fichier qui ne vient pas de l'installation officielle de Qt 6.10.3 : {path}")
        groups.setdefault(rule, []).append(path)
print("### Crates de construction (absentes du paquet)\\n\\n| Crate | Version | Licence déclarée | Retenue |\\n|---|---|---|---|")
for p in sorted((packages[i] for i in tools if packages[i]["source"]), key=lambda p: p["name"]):
    print(f"| {p['name']} | {p['version']} | {p['license']} | {keep(p['license'] or '')} |")
print("\\nBibliothèque standard de Rust 1.100.1 : MIT OR Apache-2.0, retenue MIT, liée dans l'exécutable.\\n")
print("## Fichiers livrés\n\n| Composant | Fichiers | Licence | Liaison | Obligations |\n|---|---|---|---|---|")
for rule in RULES:
    if rule in groups:
        print(f"| {rule[1]} | {len(groups[rule])} | {rule[2]} | {rule[3]} | {rule[4]} |")
qt = sorted(os.path.basename(p) for p in groups[RULES[-1]] if p.endswith(".dll"))
print(f"\nDLL et plugins Qt ({len(qt)}) : {', '.join(qt)}.\n")
gpl = [p for p in qt if any(x in p for x in ("Charts", "DataVis", "VirtualKeyboard", "Lottie", "NetworkAuth", "Graphs", "Quick3DPhysics"))]
if gpl:
    sys.exit(f"module Qt sous GPL : {gpl}")
print("Chaque fichier Qt livré est identique, par empreinte SHA-256, à celui de l'installation officielle de Qt 6.10.3.")
print("Aucun module Qt réservé à la GPL ou à la licence commerciale (Qt Charts, Data Visualization, Virtual Keyboard…) n'est présent.")
print("**Conclusion** : compatible avec une distribution d'Azuria sous la licence de son choix, propriétaire comprise, tant que Qt")
print("reste en DLL séparées. Reste à faire avant toute release : le dossier de notices complet. La licence du dépôt est à décider.")
