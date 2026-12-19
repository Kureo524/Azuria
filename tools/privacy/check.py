"""Refuse de publier une donnée personnelle ou un secret.

    python tools/privacy/check.py staged              ce qui va être commité (crochet pre-commit)
    python tools/privacy/check.py message FICHIER     le message de commit (crochet commit-msg)
    python tools/privacy/check.py push                ce qui va être poussé, historique compris (crochet pre-push)
    python tools/privacy/check.py range BASE TETE     les commits d'une PR (CI)
    python tools/privacy/check.py tree REVISION       tous les fichiers d'une révision (audit)

Sont examinés : le contenu des fichiers, leurs noms, les textes cachés des PNG, les messages, et l'identité des auteurs.
Un commit est jugé sur **chaque** version qu'il publie : corriger un fichier dans le commit suivant ne suffit pas.

Les termes propres à une personne (nom de session, nom complet) ne peuvent pas être écrits ici. Ils vont, un par ligne, dans
`.git/privacy-terms` : hors des fichiers du projet, donc impossible à publier, et commun à tous les worktrees. Le nom de la session Windows courante est toujours ajouté tout seul.
Une ligne légitime se marque avec `privacy: ok` et sa raison.
"""
import os
import re
import struct
import subprocess
import sys
import zlib

SEP = r"(?:\\{1,4}|/{1,2})"  # le JSON double les barres, un JSON dans un JSON les quadruple
RULES = [
    ("chemin d'un dossier personnel Windows", re.compile(rf"[A-Za-z]:{SEP}+Users{SEP}+(?!Public\b|Default\b|runneradmin\b|<|%|\$|\{{|\.\.\.|…)[^\\/\s\"'<>|:*?]+", re.I)),
    ("chemin d'un dossier personnel", re.compile(r"(?<![\w.])/(?:[a-z]/Users|Users|home)/(?!runner\b|<|\$|\{|\.\.\.|…)[A-Za-z0-9._-]+")),
    ("adresse mail", re.compile(r"\b[A-Za-z0-9._%+-]+@(?!users\.noreply\.github\.com\b|example\.(?:com|org)\b|[\w.-]*\.(?:png|svg|jpg|2x)\b)[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b")),
    ("jeton GitHub", re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,})")),
    ("clé d'API", re.compile(r"\b(?:sk-[A-Za-z0-9_-]{24,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|xox[abprs]-[A-Za-z0-9-]{10,})")),
    ("clé privée", re.compile(r"-----BEGIN (?:[A-Z]+ )*PRIVATE KEY-----")),
    ("mot de passe en clair", re.compile(r"(?i)\b(?:password|passwd|mot_de_passe|secret|api_key|token)\b\s*[:=]\s*[\"'][^\"'\s$<{%]{8,}[\"']")),
]
FORBIDDEN_FILES = re.compile(r"(?:^|/)(?:\.env(?!\.example)[^/]*|local\.env|CLAUDE\.local\.md|[^/]+\.(?:pfx|snk|pem|key|kdbx|user))$|^_prive/|(?:^|/)(?:id_rsa|id_ed25519)$", re.I)
NOREPLY = re.compile(r"@users\.noreply\.github\.com$|^noreply@github\.com$", re.I)
OK_MARK = "privacy: ok"


def git(*args, stdin=None):
    run = subprocess.run(["git", *args], input=stdin, capture_output=True)
    if run.returncode:
        sys.exit(f"git {' '.join(args)} : {run.stderr.decode('utf-8', 'replace')}")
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
    if len(session) >= 4 and session.lower() not in ("runneradmin", "runner", "user", "admin", "administrator", "root"):
        terms.add(session)
    return [(f"terme personnel ({t[0]}…)", re.compile(rf"(?<![A-Za-z]){re.escape(t)}(?![A-Za-z])", re.I)) for t in sorted(terms)]


def png_texts(data):
    """Textes cachés d'un PNG : auteur, logiciel, commentaires, EXIF."""
    out, at = [], 8
    while at + 8 <= len(data):
        size, kind = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + size]
        if kind in (b"tEXt", b"iTXt", b"eXIf"):
            out.append(body.decode("latin-1"))
        elif kind == b"zTXt" and b"\0" in body:
            try:
                out.append(zlib.decompress(body.split(b"\0", 1)[1][1:]).decode("latin-1"))
            except zlib.error:
                out.append("")
        at += size + 12
    return "\n".join(out)


def to_text(data):
    if data.startswith(b"\x89PNG\r\n\x1a\n"):
        return png_texts(data)
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        return data.decode("utf-16", "replace")
    # Binaire : les chaînes ASCII et UTF-16 qu'il contient (un exécutable garde les chemins de compilation).
    if b"\0" in data[:8000]:
        wide = re.findall(rb"(?:[\x20-\x7e]\0){6,}", data)
        return "\n".join([m.decode("ascii") for m in re.findall(rb"[\x20-\x7e]{6,}", data)] + [m.decode("utf-16-le") for m in wide])
    return data.decode("utf-8", "replace")


class Report:
    def __init__(self):
        self.rules = RULES + personal_terms()
        self.found = []

    def text(self, where, text):
        for number, line in enumerate(text.splitlines(), 1):
            if OK_MARK in line:
                continue
            for name, rule in self.rules:
                if rule.search(line):
                    # Le rapport ne recopie pas la donnée : il peut finir dans un journal public.
                    self.found.append(f"{where}:{number} : {name}")

    def file(self, where, path, data):
        if FORBIDDEN_FILES.search(path):
            self.found.append(f"{where} : ce fichier ne doit jamais être publié")
        self.text(f"{where} (nom)", path)
        self.text(where, to_text(data))

    def identity(self, commit, name, mail, role):
        if not NOREPLY.search(mail):
            self.found.append(f"{commit} : adresse mail réelle comme {role} (utiliser l'adresse noreply de GitHub)")
        for label, rule in self.rules:
            if label.startswith("terme personnel") and rule.search(name):
                self.found.append(f"{commit} : {label} dans le nom de {role}")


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
        changed = git("diff-tree", "-r", "-m", "--root", "--no-commit-id", "--diff-filter=AMRCT", "-z", full).decode("utf-8", "replace").split("\0")
        files = {}
        for meta, path in zip(changed[::2], changed[1::2]):
            if meta.split()[1] != "160000":  # sous-module
                files.setdefault(meta.split()[3], path)
        for oid, data in blobs(list(files)):
            report.file(f"{short} {files[oid]}", files[oid], data)


def main(args):
    report = Report()
    mode = args[0] if args else ""
    if mode == "staged":
        paths = [p for p in git("diff", "--cached", "--name-only", "--diff-filter=AMRCT", "-z").decode("utf-8", "replace").split("\0") if p]
        for path in paths:
            report.file(path, path, git("show", f":{path}"))
        mail = git("config", "user.email").decode().strip()
        report.identity("prochain commit", git("config", "user.name").decode().strip(), mail, "auteur")
    elif mode == "message":
        with open(args[1], encoding="utf-8", errors="replace") as f:
            report.text("message de commit", "".join(line for line in f if not line.startswith("#")))
    elif mode == "push":
        for line in sys.stdin:  # <réf locale> <sha local> <réf distante> <sha distant>
            parts = line.split()
            if len(parts) == 4 and set(parts[1]) != {"0"}:
                report.text("nom de branche", parts[2])
                check_commits(report, [parts[1], "--not", "--remotes=origin"])
    elif mode == "range":
        check_commits(report, [f"{args[1]}..{args[2]}"])
    elif mode == "tree":
        entries = [e.split("\t", 1) for e in git("ls-tree", "-r", "-z", args[1]).decode("utf-8", "replace").split("\0") if e]
        paths = {meta.split()[2]: path for meta, path in entries if meta.split()[1] == "blob"}
        for oid, data in blobs(list(paths)):
            report.file(paths[oid], paths[oid], data)
    else:
        sys.exit(__doc__)
    if report.found:
        print("PUBLICATION REFUSÉE : données personnelles ou secrets.\n", file=sys.stderr)
        for line in dict.fromkeys(report.found):
            print("  " + line, file=sys.stderr)
        print(f"\nSi une ligne est légitime, y ajouter « {OK_MARK} » et la raison.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    sys.exit(main(sys.argv[1:]))
