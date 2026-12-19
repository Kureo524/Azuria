"""Refuse de publier une donnée personnelle ou un secret.

    python tools/privacy/check.py install             active les crochets, pour tout le clone et ses worktrees
    python tools/privacy/check.py tree REVISION       tous les fichiers d'une révision (audit, CI)
    python tools/privacy/check.py range BASE TETE     chaque commit d'une PR (CI)
    staged, message FICHIER, push DISTANT             appelés par les crochets

Sont examinés : le contenu des fichiers, leurs noms, les métadonnées des PNG, les chaînes des binaires, les messages, les
tags, et l'identité des auteurs. Un commit est jugé sur **chaque** version qu'il publie : corriger un fichier au commit
suivant ne suffit pas.

Les termes propres à une personne (nom de session, nom complet) ne peuvent pas être écrits ici. Ils vont, un par ligne, dans
`privacy-terms`, dans le dossier que donne `git rev-parse --git-common-dir` : impossible à publier, et commun aux
worktrees. Le nom de la session Windows courante est ajouté tout seul, sauf s'il s'agit d'un mot courant.

Une ligne légitime se marque avec `privacy: ok (raison)`. Sans effet sur un secret ni sur un nom de fichier.
"""
import os
import re
import shutil
import struct
import subprocess
import sys
import zlib

SEP = r"(?:\\{1,4}|/{1,2})"  # le JSON double les barres, un JSON dans un JSON les quadruple
RULES = [
    ("chemin d'un dossier personnel Windows", re.compile(rf"[A-Za-z]:{SEP}+Users{SEP}+(?!Public\b|Default\b|runneradmin\b|<|%|\$|\{{|\.\.\.|…)[^\\/\s\"'<>|:*?]+", re.I)),
    ("chemin d'un dossier personnel", re.compile(r"(?<![\w.])/(?:[a-z]/Users|Users|home)/(?!runner\b|<|\$|\{|\.\.\.|…)[A-Za-z0-9._-]+")),
    ("adresse mail", re.compile(r"\b[A-Za-z0-9._%+-]+@(?!(?:users\.noreply\.github\.com|example\.(?:com|org)|[1-4]x\.(?:png|svg|jpg))(?![\w.-]*\w))[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b")),
    ("jeton GitHub", re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,})")),
    ("clé d'API", re.compile(r"\b(?:sk-[A-Za-z0-9_-]{24,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|xox[abprs]-[A-Za-z0-9-]{10,})")),
    ("clé privée", re.compile(r"-----BEGIN (?:[A-Z]+ )*PRIVATE KEY-----")),
    ("mot de passe en clair", re.compile(r"(?i)\b(?:password|passwd|mot_de_passe|secret|api_key|token)\b\s*[:=]\s*[\"'][^\"'\s$<{%]{8,}[\"']")),
]
SECRET = {"jeton GitHub", "clé d'API", "clé privée", "mot de passe en clair"}
# Dans un fichier de configuration, la valeur n'est pas toujours entre guillemets.
CONFIG_FILE = re.compile(r"(?:\.(?:env|ini|json|ya?ml|toml|cfg|conf|properties)|(?:^|/)[^/]*\.env\.[^/]+)$", re.I)
CONFIG_SECRET = re.compile(r"""(?i)(?<![A-Za-z])(?:password|passwd|mot_de_passe|secret|api_?key)["']?\s*[:=]\s*["']?(?![$<{%*])[^\s"',]{8,}""")
FORBIDDEN_FILES = re.compile(r"(?:^|/)(?:\.env(?!\.example)[^/]*|local\.env|CLAUDE\.local\.md|[^/]+\.(?:pfx|snk|pem|key|kdbx|user))$|^_prive/|(?:^|/)(?:id_rsa|id_ed25519)$", re.I)
NOREPLY = re.compile(r"@users\.noreply\.github\.com$|^noreply@github\.com$", re.I)
OK_MARK = re.compile(r"privacy: ok \(\S[^)]{3,}\)")
COMMON_WORDS = {"runneradmin", "runner", "user", "users", "admin", "administrator", "root", "test", "tests", "build", "data", "code", "home", "public", "default", "windows"}


def git(*args, stdin=None):
    run = subprocess.run(["git", *args], input=stdin, capture_output=True)
    if run.returncode:
        sys.exit(f"contrôle impossible, publication refusée : git {args[0]} a échoué (code {run.returncode})")
    return run.stdout


def personal_terms():
    folder = git("rev-parse", "--git-common-dir").decode("utf-8").strip()
    terms = set()
    try:
        with open(os.path.join(folder, "privacy-terms"), encoding="utf-8") as f:
            terms |= {line.strip() for line in f if line.strip() and not line.startswith("#")}
    except FileNotFoundError:
        pass
    session = os.environ.get("USERNAME") or os.environ.get("USER") or ""
    if len(session) >= 4 and session.lower() not in COMMON_WORDS:
        terms.add(session)
    return [(f"terme personnel ({t[0]}…)", re.compile(rf"(?<![A-Za-z]){re.escape(t)}(?![A-Za-z])", re.I)) for t in sorted(terms)]


def png_texts(data):
    """Métadonnées d'un PNG : auteur, logiciel, commentaires, EXIF."""
    out, at = [], 8
    while at + 8 <= len(data):
        size, kind = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + size]
        try:
            if kind == b"zTXt":
                body = zlib.decompress(body.split(b"\0", 1)[1][1:])
            elif kind == b"iTXt":
                key, rest = body.split(b"\0", 1)
                language, translated, text = rest[2:].split(b"\0", 2)
                body = b"\n".join((key, translated, zlib.decompress(text) if rest[:1] == b"\1" else text))
        except (zlib.error, IndexError, ValueError):
            pass  # bloc abîmé : on l'examine tel quel
        if kind in (b"tEXt", b"zTXt", b"iTXt"):
            out.append(any_text(body))
        elif kind == b"eXIf":
            out.append(binary_text(body))
        at += size + 12
    return "\n".join(out)


def any_text(data):
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError:
        return data.decode("cp1252", "replace")


def binary_text(data):
    """Un binaire garde des chemins de compilation, en ASCII ou en UTF-16, à une position paire ou impaire."""
    return "\n".join((any_text(data).replace("\0", "\n"), data.decode("utf-16-le", "replace"), data[1:].decode("utf-16-le", "replace"),
                      data.decode("utf-16-be", "replace"), data[1:].decode("utf-16-be", "replace")))


def to_text(data):
    if data.startswith(b"\x89PNG\r\n\x1a\n"):
        return png_texts(data)
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        return data.decode("utf-16", "replace")
    return binary_text(data) if b"\0" in data else any_text(data)


class Report:
    def __init__(self):
        self.rules = RULES + personal_terms()
        self.found = []

    def text(self, where, text, config=False):
        for number, line in enumerate(text.splitlines(), 1):
            marked = OK_MARK.search(line)
            for name, rule in self.rules:
                if rule.search(line) and (name in SECRET or not marked):
                    # Le rapport ne recopie pas la donnée : il peut finir dans un journal public.
                    self.found.append(f"{where}:{number} : {name}")
            if config and CONFIG_SECRET.search(line):
                self.found.append(f"{where}:{number} : mot de passe en clair")

    def path(self, prefix, path, oid):
        """Juge le nom, et rend une désignation du fichier qui peut être affichée."""
        hits = [name for name, rule in self.rules if rule.search(path)]
        shown = f"{prefix}[nom masqué, objet {oid[:10]}]" if hits else prefix + path
        self.found += [f"{shown} : {name} dans le nom du fichier" for name in hits]
        if FORBIDDEN_FILES.search(path):
            self.found.append(f"{shown} : ce fichier ne doit jamais être publié")
        return shown

    def files(self, prefix, entries):
        """entries : (mode, objet, chemin). Chaque chemin est jugé ; un contenu partagé n'est lu qu'une fois."""
        content = {}
        for mode, oid, path in entries:
            shown = self.path(prefix, path, oid)
            if mode != "160000":  # sous-module : seul son nom est à nous
                content.setdefault(oid, []).append((shown, path))
        for oid, data in blobs(list(content)):
            shown, path = content[oid][0]
            self.text(shown, to_text(data), any(CONFIG_FILE.search(p) for _, p in content[oid]))

    def identity(self, where, name, mail, role):
        if not NOREPLY.search(mail):
            self.found.append(f"{where} : adresse mail réelle comme {role} (utiliser l'adresse noreply de GitHub)")
        self.text(f"{where} (nom de {role})", name)


IDENT = re.compile(r"^(?:\w+ )?(.*?) ?<([^>]*)>")


def blobs(objects):
    """Contenu de nombreux objets en un seul appel à git."""
    if not objects:
        return
    raw, at = git("cat-file", "--batch", stdin="\n".join(objects).encode() + b"\n"), 0
    for oid in objects:
        end = raw.index(b"\n", at)
        size = int(raw[at:end].split()[2])
        yield oid, raw[end + 1:end + 1 + size]
        at = end + size + 2


def check_commits(report, spec):
    log = git("log", "--format=%H%x00%h%x00%an%x00%ae%x00%cn%x00%ce%x00%B%x01", *spec).decode("utf-8", "replace")
    for entry in filter(str.strip, log.split("\x01")):
        full, short, an, ae, cn, ce, body = entry.strip("\n").split("\0")
        report.identity(short, an, ae, "auteur")
        report.identity(short, cn, ce, "commiteur")
        report.text(f"{short} (message)", body)
        changed = git("diff-tree", "-r", "-m", "--root", "--no-commit-id", "--no-renames", "--diff-filter=AMT", "-z", full)
        changed = changed.decode("utf-8", "replace").split("\0")
        report.files(f"{short} ", {(m.split()[1], m.split()[3], p) for m, p in zip(changed[::2], changed[1::2])})


def check_push(report, remote, lines):
    """Protocole de pre-push : <réf locale> <objet local> <réf distante> <objet distant>, séparés par des espaces."""
    known = published(remote)
    for line in filter(None, lines.split(b"\n")):
        parts = line.split(b" ")
        if len(parts) != 4 or not re.fullmatch(rb"[0-9a-f]{40,64}", parts[1]):
            sys.exit("contrôle impossible, publication refusée : ligne de pre-push inattendue")
        oid, target = parts[1].decode(), parts[2].decode("utf-8", "replace")
        if set(oid) == {"0"}:
            continue  # suppression d'une branche
        report.text("nom de branche ou de tag", target)
        while git("cat-file", "-t", oid).strip() == b"tag":  # un tag annoté porte un auteur et un message
            header, _, message = git("cat-file", "tag", oid).decode("utf-8", "replace").partition("\n\n")
            tagger = next((h for h in header.splitlines() if h.startswith("tagger ")), "")
            report.identity("tag", *IDENT.match(tagger).groups(), "auteur") if tagger else None
            report.text("tag (en-tête)", "\n".join(h for h in header.splitlines() if not h.startswith("tagger ")))  # dont son nom d'origine
            report.text("tag (message)", message)
            oid = header.split()[1]
        if git("cat-file", "-t", oid).strip() != b"commit":
            sys.exit("contrôle impossible, publication refusée : seul un commit peut être poussé")
        check_commits(report, [oid, "--not", *known] if known else [oid])


def published(remote):
    """Ce que le dépôt distant possède vraiment, demandé à lui : les références locales peuvent mentir ou dater."""
    asked = [line.split(b"\t")[0] for line in git("ls-remote", remote).splitlines()]
    types = git("cat-file", "--batch-check=%(objectname) %(objecttype)", stdin=b"\n".join(asked) + b"\n").decode().splitlines()
    return sorted({line.split()[0] for line in types if line.endswith((" commit", " tag"))})


def install():
    """Copie le contrôle dans le dossier commun de Git : actif dans tous les worktrees, quelle que soit la branche."""
    folder = os.path.join(os.path.abspath(git("rev-parse", "--git-common-dir").decode("utf-8").strip()), "privacy-hooks")
    os.makedirs(folder, exist_ok=True)
    shutil.copyfile(os.path.abspath(__file__), os.path.join(folder, "check.py"))
    for hook, call in (("pre-commit", "staged"), ("pre-merge-commit", "staged"), ("commit-msg", 'message "$1"'), ("pre-push", 'push "$1"')):
        path = os.path.join(folder, hook)
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(f'#!/bin/sh\nexec python "$(dirname "$0")/check.py" {call}\n')
        os.chmod(path, 0o755)
    git("config", "core.hooksPath", folder.replace("\\", "/"))
    print("Crochets actifs pour ce clone et ses worktrees. À relancer quand tools/privacy/check.py change.")


def main(args):
    report = Report()
    mode = args[0] if args else ""
    if mode == "install":
        return install()
    if mode == "staged":
        # ADDED, MODIFIED... lus dans l'index : mode et objet, sans passer par le dossier de travail.
        raw = git("diff", "--cached", "--raw", "--no-renames", "--diff-filter=AMT", "--abbrev=64", "-z").decode("utf-8", "replace").split("\0")
        report.files("", [(m.split()[1], m.split()[3], p) for m, p in zip(raw[::2], raw[1::2])])
        for variable, role in (("GIT_AUTHOR_IDENT", "auteur"), ("GIT_COMMITTER_IDENT", "commiteur")):
            report.identity("prochain commit", *re.match(r"(.*?) ?<([^>]*)>", git("var", variable).decode("utf-8", "replace")).groups(), role)
    elif mode == "message":
        with open(args[1], encoding="utf-8", errors="replace") as f:
            report.text("message de commit", "".join(line for line in f if not line.startswith("#")))
    elif mode == "push":
        check_push(report, args[1] if len(args) > 1 else "", sys.stdin.buffer.read())
    elif mode == "range":
        check_commits(report, [f"{args[1]}..{args[2]}"])
    elif mode == "tree":
        entries = [e.split("\t", 1) for e in git("ls-tree", "-r", "-z", args[1]).decode("utf-8", "replace").split("\0") if e]
        report.files("", [(meta.split()[0], meta.split()[2], path) for meta, path in entries])
    else:
        sys.exit(__doc__)
    if report.found:
        print("PUBLICATION REFUSÉE : données personnelles ou secrets.\n", file=sys.stderr)
        for line in dict.fromkeys(report.found):
            print("  " + line, file=sys.stderr)
        print(f"\nSi une ligne est légitime, y ajouter « privacy: ok (raison) ».", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main(sys.argv[1:]))
