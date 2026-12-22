"""Tests du garde-fou, dans un vrai dépôt Git jetable.   python -m unittest discover -s tools/privacy

Les données d'exemple sont assemblées à l'exécution : écrites telles quelles, elles feraient refuser ce fichier.
"""
import os
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib

CHECK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "check.py")
USER = "jean" + "dupont"
NOREPLY = "1+test@users.noreply.github.com"
REAL_MAIL = "jean.dupont" + "@" + "mail.fr"
WINDOWS = "C:" + "\\Users\\" + USER + "\\projet"


class Guard(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.dir = self.temp.name
        self.env = {**os.environ, "USERNAME": USER, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_SYSTEM": os.devnull}
        self.git("init", "-q", "-b", "dev")
        self.identity("Testeur", NOREPLY)
        self.write("depart.txt", "rien à signaler")
        self.commit("Start")

    def tearDown(self):
        self.temp.cleanup()

    def git(self, *args, **kw):
        return subprocess.run(["git", *args], cwd=self.dir, env=self.env, capture_output=True, text=True, encoding="utf-8", check=True, **kw).stdout.strip()

    def identity(self, name, mail):
        self.git("config", "user.name", name)
        self.git("config", "user.email", mail)

    def write(self, path, content):
        full = os.path.join(self.dir, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "wb") as f:
            f.write(content if isinstance(content, bytes) else content.encode("utf-8"))

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-q", "-m", message)
        return self.git("rev-parse", "HEAD")

    def remote(self, name, oid=None):
        """Un vrai dépôt distant, dans un dossier, qui possède déjà `oid`."""
        path = os.path.join(self.dir, ".git", name + ".git")
        self.git("init", "-q", "--bare", path)
        self.git("remote", "add", name, path)
        if oid:
            self.git("push", "-q", name, f"{oid}:refs/heads/dev")

    def check(self, *args, stdin=""):
        run = subprocess.run([sys.executable, CHECK, *args], cwd=self.dir, env=self.env, input=stdin.encode("utf-8"), capture_output=True)
        errors = run.stderr.decode("utf-8")
        self.assertIn(run.returncode, (0, 1), errors)
        return run.returncode == 0, errors

    def staged(self, content, path="f.txt"):
        self.write(path, content)
        self.git("add", "-A")
        ok, _ = self.check("staged")
        self.git("rm", "-q", "-f", "--cached", path)
        os.remove(os.path.join(self.dir, path))
        return ok

    def test_home_paths_in_every_form(self):
        other = "quelqu" + "un"
        for text in (WINDOWS, WINDOWS.replace("\\", "\\\\"), WINDOWS.replace("\\", "\\" * 4), WINDOWS.replace("\\", "/"),
                     "c:" + "/users/" + other + "/x", "/c" + "/Users/" + other, "/home" + "/" + other + "/x"):
            self.assertFalse(self.staged(text), text)

    def test_neutral_paths_pass(self):
        for text in ("C:\\Users\\Public\\x", "C:\\Users\\<nom>\\x", "%USERPROFILE%\\x", "C:\\Users\\%USERNAME%\\x", "$HOME/x",
                     "C:\\Users\\runneradmin\\x", "~/.cargo", "Windows Users are many"):
            self.assertTrue(self.staged(text), text)

    def test_session_name_alone(self):
        self.assertFalse(self.staged(f"profil de {USER}"))
        self.assertFalse(self.staged("x", f"notes-{USER}.txt"))
        self.assertTrue(self.staged(f"{USER}esque n'est pas un nom"))

    def test_local_terms_are_used_and_never_published(self):
        self.write(".git/privacy-terms", "# nom complet\nCamille Martin\n")
        self.write("f.txt", "par camille martin")
        self.git("add", "f.txt")
        ok, report = self.check("staged")
        self.assertFalse(ok)
        self.assertNotIn("martin", report.lower())  # le rapport ne répète pas la donnée

    def test_secrets(self):
        for text in ("ghp" + "_" + "a1B2" * 9, "AKIA" + "ABCDEFGHIJKLMNOP", "-----BEGIN RSA " + "PRIVATE KEY-----",
                     "pass" + 'word = "hunter2hunter2"', "contact : " + REAL_MAIL, "jean" + "@" + "example.com.fr"):
            self.assertFalse(self.staged(text), text)
        for text in ("password = os.environ['X']", 'token: "${{ secrets.T }}"', NOREPLY, "icone@2x.png"):
            self.assertTrue(self.staged(text), text)

    def test_forbidden_files(self):
        for path in ("local.env", ".env", "cle.pfx", "CLAUDE.local.md", "_prive/x.md", "src/App.csproj.user"):
            self.assertFalse(self.staged("x", path), path)
        self.assertTrue(self.staged("QT_ROOT=", "local.env.example"))

    def test_png_metadata_and_binary_strings(self):
        def png(body):
            chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
            return b"\x89PNG\r\n\x1a\n" + body(chunk) + chunk(b"IEND", b"")
        self.assertFalse(self.staged(png(lambda c: c(b"tEXt", b"Author\0" + USER.encode())), "a.png"))
        self.assertFalse(self.staged(png(lambda c: c(b"zTXt", b"Author\0\0" + zlib.compress(USER.encode()))), "a.png"))
        self.assertFalse(self.staged(png(lambda c: c(b"iTXt", b"Author\0\1\0\0\0" + zlib.compress(USER.encode()))), "a.png"))
        self.assertFalse(self.staged(png(lambda c: c(b"eXIf", b"MM\0*" + USER.encode("utf-16-le"))), "a.png"))
        self.assertTrue(self.staged(png(lambda c: c(b"tEXt", b"Software\0Inkscape")), "a.png"))
        self.assertFalse(self.staged(b"MZ\0\0" + WINDOWS.encode() + b"\0", "a.bin"))
        self.assertFalse(self.staged(b"MZ\0\0" + WINDOWS.encode("utf-16-le") + b"\0", "a.bin"))

    def test_author_identity_is_accepted(self):  # décision du 22 décembre 2026
        for name, mail in (("Testeur", REAL_MAIL), (USER.upper(), NOREPLY)):
            self.identity(name, mail)
            self.assertTrue(self.staged("x"))

    def test_message(self):
        self.write("msg", "Add thing\n\nvu dans " + WINDOWS)
        self.assertFalse(self.check("message", "msg")[0])
        self.write("msg", "Add thing\n# " + WINDOWS)
        self.assertTrue(self.check("message", "msg")[0])

    def test_a_fix_in_a_later_commit_does_not_hide_the_leak(self):
        base = self.git("rev-parse", "HEAD")
        self.remote("origin")
        self.write("f.txt", WINDOWS)
        self.commit("Add")
        self.write("f.txt", "corrigé")
        head = self.commit("Clean")
        self.assertTrue(self.check("tree", "HEAD")[0])
        self.assertFalse(self.check("range", base, head)[0])
        self.assertFalse(self.check("push", "origin", stdin=f"refs/heads/dev {head} refs/heads/dev {'0' * 40}\n")[0])

    def test_push_ignores_what_is_already_public(self):
        self.write("f.txt", WINDOWS)
        leaked = self.commit("Add")
        self.remote("origin", leaked)
        self.remote("autre")
        self.write("f.txt", "corrigé")
        head = self.commit("Clean")
        line = f"refs/heads/dev {head} refs/heads/dev {leaked}\n"
        self.assertTrue(self.check("push", "origin", stdin=line)[0])
        self.assertFalse(self.check("push", "autre", stdin=line)[0])  # un autre dépôt ne l'a pas encore
        self.git("remote", "set-url", "origin", self.git("remote", "get-url", "autre"))
        self.assertFalse(self.check("push", "origin", stdin=line)[0])  # ni celui-ci depuis que son adresse a changé

    def test_annotated_tag(self):
        self.remote("origin", "HEAD")
        for message, mail, fine in (("v1", NOREPLY, True), ("vu par " + USER, NOREPLY, False), ("v1", REAL_MAIL, True)):
            self.identity("Testeur", mail)
            self.git("tag", "-f", "-a", "v1", "-m", message)
            oid = self.git("rev-parse", "v1")
            self.assertEqual(self.check("push", "origin", stdin=f"refs/tags/v1 {oid} refs/tags/v1 {'0' * 40}\n")[0], fine)

        self.identity("Testeur", NOREPLY)
        self.git("tag", "-a", "pour-" + USER, "-m", "v1")  # le nom d'origine reste dans l'objet
        oid = self.git("rev-parse", "pour-" + USER)
        self.assertFalse(self.check("push", "origin", stdin=f"refs/tags/v2 {oid} refs/tags/v2 {'0' * 40}\n")[0])

    def test_unexpected_push_line_is_refused(self):
        run = subprocess.run([sys.executable, CHECK, "push", "origin"], cwd=self.dir, env=self.env, input=b"n'importe quoi\n", capture_output=True)
        self.assertNotEqual(run.returncode, 0)

    def test_same_content_under_two_names(self):
        self.write("a.txt", "")
        self.write(f"z-{USER}.txt", "")
        self.commit("Add")
        ok, report = self.check("tree", "HEAD")
        self.assertFalse(ok)
        self.assertNotIn(USER, report)  # le nom n'est pas recopié dans le rapport

    def test_installed_hooks_cover_every_worktree(self):
        self.git("config", "user.name", "Testeur")
        self.assertTrue(self.check("install")[0])
        other = os.path.join(self.dir, "ailleurs")
        self.git("worktree", "add", "-q", "-b", "autre", other, "HEAD")
        with open(os.path.join(other, "f.txt"), "w", encoding="utf-8") as f:
            f.write(WINDOWS)
        subprocess.run(["git", "add", "-A"], cwd=other, env=self.env, check=True)
        bad = subprocess.run(["git", "commit", "-q", "-m", "Add"], cwd=other, env=self.env, capture_output=True)
        self.assertNotEqual(bad.returncode, 0)

    def test_hook_asks_the_address_really_pushed_to(self):
        self.write("f.txt", WINDOWS)
        leaked = self.commit("Add")
        self.remote("origin", leaked)  # la lecture possède déjà la fuite, la destination non
        self.remote("autre")
        self.git("config", "remote.origin.pushurl", self.git("remote", "get-url", "autre"))
        self.assertTrue(self.check("install")[0])
        run = subprocess.run(["git", "push", "-q", "origin", "HEAD:refs/heads/x"], cwd=self.dir, env=self.env, capture_output=True)
        self.assertNotEqual(run.returncode, 0)

    def test_marked_line(self):
        self.assertTrue(self.staged(WINDOWS + "  # privacy: ok (exemple de la doc)"))
        self.assertFalse(self.staged(WINDOWS + "  # privacy: ok"))  # la raison est obligatoire
        self.assertFalse(self.staged("ghp" + "_" + "a1B2" * 9 + "  # privacy: ok (exemple de la doc)"))

    def test_encodings(self):
        self.write(".git/privacy-terms", "Hélène\n")
        for data in ("par Hélène".encode("cp1252"), "par Hélène".encode("utf-16"), "par Hélène".encode("utf-16-le"), b"x" + "par Hélène".encode("utf-16-le")):
            self.assertFalse(self.staged(data), data)

    def test_config_files(self):
        key = "pass" + "word"
        for path, text in (("a.ini", key + "=hunter2hunter2"), ("a.json", f'  "{key}": "hunter2hunter2"'), ("b.json", '{"a":1,"' + key + '":"hunter2hunter2"}'), ("a.yml", "db_" + key + ": hunter2hunter2")):
            self.assertFalse(self.staged(text, path), path)
        self.assertTrue(self.staged(key + ": ${{ secrets.X }}", "a.yml"))


if __name__ == "__main__":
    unittest.main()
