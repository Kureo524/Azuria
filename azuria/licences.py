"""Inventaire des licences du paquet d'Azuria. Une licence, un module ou un fichier inconnu arrête le script (code 1).

    python licences.py DOSSIER_LIVRÉ --crt DOSSIER_RUNTIME_MSVC --out LICENCES.md     (depuis azuria/, QT_ROOT défini)

Les crates viennent de `Cargo.lock` (cargo metadata), les fichiers du dossier livré. Le fichier produit est écrit en
UTF-8 par le script lui-même : il ne dépend pas de la page de code de la console.

- Chaque fichier Qt livré doit être identique, octet pour octet, à celui de l'installation officielle de Qt, **et**
  appartenir à un module de la liste blanche ci-dessous, dont la licence LGPL-3.0 a été vérifiée. Un module nouveau
  (Qt Quick Controls, Qt Quick Shapes…) arrête le script : on vérifie sa licence, puis on l'ajoute ici.
- Chaque DLL du runtime MSVC doit être identique à celle du dossier redistribuable de Visual Studio.
"""
import argparse
import hashlib
import json
import os
import subprocess
import sys

ROOT_CRATE = "azuria-app"
ALLOWED = {"MIT", "Apache-2.0", "Zlib", "Unlicense", "Unicode-3.0", "BSD-3-Clause"}

# Modules Qt examinés, tous sous LGPL-3.0 (https://doc.qt.io/qt-6/licensing.html, modules « Qt Essentials » et
# Qt SVG). Rien d'autre n'est accepté sans examen.
QT_LGPL_DLLS = {
    "Qt6Core.dll", "Qt6Gui.dll", "Qt6Network.dll", "Qt6OpenGL.dll", "Qt6Qml.dll", "Qt6QmlMeta.dll",
    "Qt6QmlModels.dll", "Qt6QmlWorkerScript.dll", "Qt6Quick.dll", "Qt6QuickEffects.dll", "Qt6QuickShapes.dll",
    "Qt6Svg.dll",
}
QT_LGPL_DIRS = {
    # plugins de Qt GUI, Qt Network et Qt SVG
    "generic", "iconengines", "imageformats", "networkinformation", "platforms", "tls",
    # modules QML de Qt Qml
    "qml/QML", "qml/QtQml", "qml/QtQml/Models", "qml/QtQml/WorkerScript",
    # modules QML de Qt Quick, Qt Quick Shapes et Qt Quick Effects (qtdeclarative, LGPL-3.0 au choix, vérifié le
    # 22 décembre 2026 sur les en-têtes SPDX de Qt 6.10.3)
    "qml/QtQuick", "qml/QtQuick/Effects", "qml/QtQuick/Shapes", "qml/QtQuick/Window",
}
MSVC_RUNTIME = {"msvcp140.dll", "msvcp140_1.dll", "msvcp140_2.dll", "vcruntime140.dll", "vcruntime140_1.dll"}
OWN_FILES = {
    "azuria.exe": ("Azuria", "à décider (réserve R12)", "exécutable", "crates ci-dessus"),
    "azuria-recovery.exe": ("Azuria, secours", "à décider (réserve R12)", "exécutable", "crates ci-dessus"),
    "versions.txt": ("Versions de construction", "propre au projet", "fichier", "aucune"),
    "LICENCES.md": ("Ce fichier", "propre au projet", "fichier", "aucune"),
    "Inter-LICENSE.txt": ("Police Inter, intégrée à azuria.exe", "SIL OFL 1.1", "ressource de l'exécutable",
                          "licence livrée à côté, police non vendue seule"),
}
MSVC_ROW = ("Runtime Microsoft Visual C++ 14.44", "redistribuable Microsoft", "DLL", "fichiers inchangés, à côté de l'application")
QT_ROW = ("Qt 6.10.3", "LGPL-3.0", "DLL et plugins, **liaison dynamique**",
          "licence et avis joints, source de Qt 6.10.3 proposée, DLL remplaçables par l'utilisateur")


class Refused(Exception):
    pass


def cargo_metadata():
    run = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
        capture_output=True, encoding="utf-8")
    if run.returncode:
        raise Refused(f"cargo metadata a échoué : {run.stderr.strip()}")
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
        raise Refused("crate sans licence déclarée")
    parts = []
    for part in expr.replace("(", "").replace(")", "").split(" AND "):
        options = [o.strip() for o in part.replace("/", " OR ").split(" OR ")]
        chosen = "MIT" if "MIT" in options else options[0]
        if chosen not in ALLOWED:
            raise Refused(f"licence à examiner : {expr}")
        parts.append(chosen)
    return " et ".join(parts)


def sha(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def official_qt(qt):
    """Fichiers de l'installation officielle de Qt, par nom."""
    found = {}
    for top in ("bin", "plugins", "qml"):
        for base, _, files in os.walk(os.path.join(qt, top)):
            for f in files:
                found.setdefault(f, []).append(os.path.join(base, f))
    return found


def classify(dist, crt, qt):
    """Range chaque fichier livré, ou refuse le paquet."""
    official = official_qt(qt)
    rows = {}
    for base, _, files in os.walk(dist):
        for f in files:
            full = os.path.join(base, f)
            path = os.path.relpath(full, dist).replace("\\", "/")
            folder = os.path.dirname(path)
            if path in OWN_FILES:
                row = OWN_FILES[path]
            elif path in MSVC_RUNTIME:
                reference = os.path.join(crt, f)
                if not os.path.isfile(reference) or sha(full) != sha(reference):
                    raise Refused(f"runtime MSVC différent de celui de Visual Studio : {path}")
                row = MSVC_ROW
            else:
                if not any(sha(full) == sha(o) for o in official.get(f, ())):
                    raise Refused(f"fichier inconnu, absent de l'installation officielle de Qt : {path}")
                if not (folder == "" and f in QT_LGPL_DLLS) and folder not in QT_LGPL_DIRS:
                    raise Refused(f"module Qt non examiné : {path} (vérifier sa licence, puis l'ajouter à la liste blanche)")
                row = QT_ROW
            rows.setdefault(row, []).append(path)
    return rows


def inventory(dist, crt):
    qt = os.environ.get("QT_ROOT")
    if not qt:
        raise Refused("QT_ROOT absent (voir local.env.example)")
    meta = cargo_metadata()
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = next((i for i, p in packages.items() if p["name"] == ROOT_CRATE), None)
    if root is None:
        raise Refused(f"crate {ROOT_CRATE} absent")
    linked = closure(packages, nodes, root, False)
    tools = closure(packages, nodes, root, True) - linked

    def external(ids):
        return sorted((packages[i] for i in ids if packages[i]["source"]), key=lambda p: (p["name"], p["version"]))

    out = ["# Licences du paquet d'Azuria", "",
           "Produit par `azuria/licences.py` à partir de `Cargo.lock` et du dossier livré. Une licence ou un module inconnu fait échouer le script.", "",
           "## Crates liées dans l'exécutable (liaison statique)", "",
           "| Crate | Version | Licence déclarée | Retenue |", "|---|---|---|---|"]
    out += [f"| {p['name']} | {p['version']} | {p['license']} | {keep(p['license'])} |" for p in external(linked)]
    out += ["", "Bibliothèque standard de Rust 1.100.1 : MIT OR Apache-2.0, retenue MIT, liée dans l'exécutable.",
            "Obligation : joindre les textes et mentions de copyright (MIT, Apache-2.0, Zlib, Unicode) dans les notices.", "",
            "### Crates de construction (absentes du paquet)", "",
            "| Crate | Version | Licence déclarée | Retenue |", "|---|---|---|---|"]
    out += [f"| {p['name']} | {p['version']} | {p['license']} | {keep(p['license'])} |" for p in external(tools)]

    rows = classify(dist, crt, qt)
    order = list(OWN_FILES.values()) + [MSVC_ROW, QT_ROW]
    qt_dlls = sorted(os.path.basename(p) for p in rows.get(QT_ROW, []) if p.endswith(".dll"))
    out += ["", "## Fichiers livrés", "", "| Composant | Fichiers | Licence | Liaison | Obligations |", "|---|---|---|---|---|"]
    out += [f"| {r[0]} | {len(rows[r])} | {r[1]} | {r[2]} | {r[3]} |" for r in order if r in rows]
    out += ["", f"DLL et plugins Qt ({len(qt_dlls)}) : {', '.join(qt_dlls)}.", "",
            "Chaque fichier Qt livré est identique, par empreinte SHA-256, à celui de l'installation officielle de Qt 6.10.3,",
            "et appartient à un module de la liste blanche (LGPL-3.0). Chaque DLL du runtime MSVC est identique à celle de",
            "Visual Studio. Reste à faire avant toute release : le dossier de notices complet, et le choix de la licence du",
            "dépôt (R12)."]
    return "\n".join(out) + "\n"


def main():
    parser = argparse.ArgumentParser(description="Inventaire des licences du paquet d'Azuria.")
    parser.add_argument("dist")
    parser.add_argument("--crt", required=True, help="dossier Microsoft.VC143.CRT de Visual Studio")
    parser.add_argument("--out", required=True, help="fichier à écrire, en UTF-8")
    args = parser.parse_args()
    try:
        if not os.path.isdir(args.dist):
            raise Refused(f"dossier livré introuvable : {args.dist}")
        text = inventory(args.dist, args.crt)
    except Refused as refused:
        sys.stderr.reconfigure(encoding="utf-8")
        print(f"licences.py : {refused}", file=sys.stderr)
        return 1
    with open(args.out, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
