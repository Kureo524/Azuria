"""Joue le vrai clavier d'Azuria : Ctrl+Alt+Espace, règles, et la touche Windows en option.

    python keys_check.py DOSSIER [--hook] [--only MOT,MOT]

DOSSIER contient azuria.exe. De vraies touches sont envoyées : session inoccupée seulement. Sans `--hook`, aucun crochet clavier
n'est posé. `--hook` essaie la touche Windows et de faux programmes nommés comme ceux de Riot : **machine jetable seulement
(CI)**, jamais un PC où un anti-triche tourne.
La configuration de l'utilisateur n'est pas touchée : le banc refuse de partir s'il y en a une.
Code 0 si tout est bon.
"""
import argparse
import ctypes as C
import ctypes.wintypes as W
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

import session_check as session
from session_check import kernel, user, wait

CTRL, ALT, ALTGR, SPACE, WIN, R, ESCAPE = 0xA2, 0xA4, 0xA5, 0x20, 0x5B, 0x52, 0x1B
SHORTCUT, WINDOWS_KEY = "lanceur demandé (Ctrl+Alt+Espace)", "lanceur demandé (touche Windows)"
user.GetForegroundWindow.restype = user.CreateWindowExW.restype = C.c_void_p
user.VkKeyScanW.restype = C.c_short


class Key(C.Structure):
    _fields_ = [("key", W.WORD), ("scan", W.WORD), ("flags", W.DWORD), ("time", W.DWORD), ("extra", C.c_size_t)]


class Input(C.Structure):
    class Either(C.Union):
        _fields_ = [("key", Key), ("size", C.c_ubyte * 32)]
    _fields_ = [("kind", W.DWORD), ("of", Either)]


def send(key, up=False):
    event = Input(kind=1)
    extended = 1 if key in (ALTGR, WIN) else 0
    event.of.key = Key(key, user.MapVirtualKeyW(key, 0), extended | (2 if up else 0), 0, 0)
    assert user.SendInput(1, C.byref(event), C.sizeof(Input)) == 1, "touche refusée : fenêtre active en administrateur ?"
    time.sleep(0.012)


def press(*keys):
    for key in keys:
        send(key)
    for key in reversed(keys):
        send(key, up=True)


def held():
    return [hex(key) for key in range(7, 255) if user.GetAsyncKeyState(key) & 0x8000]


def program(window):
    owner = W.DWORD()
    user.GetWindowThreadProcessId(C.c_void_p(window), C.byref(owner))
    return owner.value, next((name for name, pid, _ in session.processes() if pid == owner.value), "?")


def activate(window):
    # Une touche Alt tapée autorise un programme d'arrière-plan à changer la fenêtre active.
    user.keybd_event(0x12, 0, 0, 0)
    user.SetForegroundWindow(C.c_void_p(window))
    user.keybd_event(0x12, 0, 2, 0)
    return wait(2, lambda: user.GetForegroundWindow() == window) is not None


def window_of(name, within=8):
    """La fenêtre visible du programme de ce nom."""
    found = []
    kind = C.WINFUNCTYPE(C.c_int, C.c_void_p, C.c_ssize_t)

    def look(window, _):
        if user.IsWindowVisible(C.c_void_p(window)) and program(window)[1] == name:
            found.append(window)
        return 1

    wait(within, lambda: user.EnumWindows(kind(look), 0) and found)
    return found[0] if found else None


class Field:
    """Un champ de texte à nous, actif, où tombent les touches du banc."""
    def __enter__(self):
        style = 0x10CF0000 | 0x80
        self.window = user.CreateWindowExW(8, "EDIT", "", style, 200, 200, 320, 90, None, None, None, None)
        assert activate(self.window), "le banc n'a pas le clavier"
        user.SetFocus(C.c_void_p(self.window))
        return self

    def __exit__(self, *_):
        user.DestroyWindow(C.c_void_p(self.window))

    def pump(self, during=0.15):
        message, begun = W.MSG(), time.perf_counter()
        while time.perf_counter() - begun < during:
            while user.PeekMessageW(C.byref(message), None, 0, 0, 1):
                user.TranslateMessage(C.byref(message))
                user.DispatchMessageW(C.byref(message))
            time.sleep(0.003)

    def type_brace(self):
        """« { » puis Espace, AltGr encore enfoncée, comme en tapant vite sur un clavier français."""
        user.SetWindowTextW(C.c_void_p(self.window), "")
        brace = user.VkKeyScanW(C.c_wchar("{"))
        send(ALTGR)
        press(brace & 0xFF if brace != -1 else 0x34)
        press(SPACE)
        send(ALTGR, up=True)
        self.pump()
        text = C.create_unicode_buffer(40)
        user.GetWindowTextW(C.c_void_p(self.window), text, 40)
        return text.value


class Check:
    def __init__(self, folder, options):
        self.azuria, self.options, self.failed = os.path.join(folder, "azuria.exe"), options, []
        self.config = os.path.join(os.environ["APPDATA"], "Azuria", "config.json")
        self.work = tempfile.mkdtemp(prefix="azuria-touches-")
        self.process, self.others = None, []

    def say(self, name, ok, detail=""):
        print("ok" if ok else "KO", name, "|", detail)
        if not ok:
            self.failed.append(name)

    def start(self, keys=None):
        if keys is not None:
            os.makedirs(os.path.dirname(self.config), exist_ok=True)
            with open(self.config, "w", encoding="utf-8") as file:
                json.dump({"schemaVersion": 1, "keys": keys}, file)
        self.log = open(os.path.join(self.work, f"azuria-{time.time_ns()}.log"), "w+b")
        self.process = subprocess.Popen([self.azuria], stderr=self.log)
        # Prête : son raccourci est pris, ou elle dit qu'il ne l'est pas.
        ready = wait(15, lambda: not self.free() or "Ctrl+Alt+Espace est pris" in self.text())
        session.steady(5, session.hidden)
        return ready

    def text(self):
        with open(self.log.name, encoding="utf-8", errors="replace") as file:
            return file.read()

    def asked(self, what, expected, within=2):
        wait(within, lambda: self.text().count(what) >= expected)
        time.sleep(0.05)
        return self.text().count(what)

    def free(self):
        """Ctrl+Alt+Espace est-il libre ? Pris puis rendu aussitôt."""
        if not user.RegisterHotKey(None, 77, 0x4003, SPACE):
            return False
        user.UnregisterHotKey(None, 77)
        return True

    def quit(self):
        code = subprocess.run([self.azuria, "--quit"], stderr=subprocess.DEVNULL, timeout=30).returncode
        self.process.wait(10)
        if os.path.exists(self.config):
            os.remove(self.config)
        return code

    def fake(self, name, window=False):
        """Un vrai programme de Windows sous un autre nom : en arrière-plan, ou dans une console visible."""
        path = os.path.join(self.work, name)
        if not os.path.exists(path):
            shutil.copy(os.path.join(os.environ["SystemRoot"], "System32", "cmd.exe" if window else "ping.exe"), path)
        command = ["conhost.exe", path, "/k"] if window else [path, "-n", "60", "127.0.0.1"]
        flags = 0 if window else 0x08000000
        # L'entrée reste ouverte : sans clavier (CI), la console finirait aussitôt.
        process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, creationflags=flags)
        self.others.append(process)
        return process

    def close(self, process):
        process.kill()
        process.wait()

    def hooked(self):
        lines = [line for line in self.text().splitlines() if "crochet clavier" in line]
        return bool(lines) and lines[-1].endswith("posé")

    # --- Les essais ---------------------------------------------------------------------------------------------------

    def shortcut(self):
        self.start()
        with Field() as field:
            for _ in range(20):
                press(CTRL, ALT, SPACE)
                field.pump(0.03)
            got = self.asked(SHORTCUT, 20)
            self.say("Ctrl+Alt+Espace : entendu à chaque fois", got == 20, f"{got}/20")
            send(CTRL), send(ALT)
            for _ in range(15):
                send(SPACE)
            for key in (SPACE, ALT, CTRL):
                send(key, up=True)
            got = self.asked(SHORTCUT, 21) - 20
            self.say("touche laissée enfoncée : une seule demande", got == 1, got)
            before = self.text().count(SHORTCUT)
            with_azuria = [field.type_brace() for _ in range(5)]
            got = self.text().count(SHORTCUT) - before
            self.say("AltGr + { puis Espace : pas une demande", got == 0, f"{got} demandes, écrit {with_azuria[0]!r}")
            code = self.quit()
            self.say("fermeture : raccourci rendu", code == 0 and self.free(), code)
            without = field.type_brace()
            self.say("... et le texte tapé est le même sans Azuria", set(with_azuria) == {without}, f"{without!r}")
        self.say("aucune touche ne reste enfoncée", not held(), held())

    def killed(self):
        self.start()
        taken = not self.free()
        self.process.kill()
        self.process.wait()
        self.say("Azuria tuée : raccourci rendu par Windows", taken and wait(3, self.free) is not None)
        wait(8, lambda: not session.ours())

    def taken(self):
        user.RegisterHotKey(None, 5, 0x4003, SPACE)
        self.start()
        told, alive = "est pris par un autre programme" in self.text(), self.process.poll() is None
        user.UnregisterHotKey(None, 5)
        with Field():  # la fenêtre active change : nouvel essai
            again = wait(3, lambda: not self.free())
        self.say("raccourci déjà pris : dit, Azuria continue, et le reprend une fois libre", told and alive and again is not None, f"{told}, {alive}, {again is not None}")
        self.quit()

    def rules(self):
        self.start({"apps": {"essai-actif.exe": "off"}, "games": {"essai-fond.exe": "off"}})
        base = not self.free()
        app = self.fake("essai-actif.exe", window=True)
        window = window_of("essai-actif.exe")
        assert window and activate(window), "la fausse application n'est pas active"
        off = wait(3, self.free)
        with Field():
            back = wait(3, lambda: not self.free())
        self.close(app)
        self.say("règle d'application : raccourci laissé à l'application active, repris ensuite", base and off is not None and back is not None, f"rendu en {off} ms, repris en {back} ms")
        game = self.fake("essai-fond.exe")
        off = wait(4, self.free)
        self.close(game)
        back = wait(4, lambda: not self.free())
        self.say("règle de jeu : vaut aussi en arrière-plan", off is not None and back is not None, f"rendu en {off} ms, repris en {back} ms")
        self.say("aucun crochet sans l'option", "crochet" not in self.text())
        self.quit()

    def idle(self):
        """Le coût de la surveillance, avec une règle de jeu : le cas où elle regarde chaque seconde."""
        self.start({"windowsKey": self.options.hook, "games": {"essai-fond.exe": "off"}})
        handle = C.c_void_p(kernel.OpenProcess(0x1000, False, self.process.pid))

        def cpu():
            times = [W.FILETIME() for _ in range(4)]
            kernel.GetProcessTimes(handle, *map(C.byref, times))
            return sum(t.dwHighDateTime << 32 | t.dwLowDateTime for t in times[2:]) / 1e4

        time.sleep(4)
        seconds, last = [], cpu()
        for _ in range(30):
            time.sleep(1)
            now = cpu()
            seconds.append((now - last) / 10)
            last = now
        mean = statistics.mean(seconds)
        self.say("repos, surveillance active : 0,1 % d'un cœur au plus", mean <= 0.1, f"moyenne {mean:.3f} %, pire seconde {max(seconds):.2f} %")
        kernel.CloseHandle(handle)
        self.quit()

    def windows_key(self):
        if not self.options.hook:
            return
        self.start({"windowsKey": True})
        self.say("touche Windows demandée : crochet posé", wait(4, self.hooked) is not None)

        def start_menu():
            return program(user.GetForegroundWindow())[1].startswith(("startmenu", "search", "shellexperience"))

        with Field() as field:
            opened = 0
            for _ in range(20):
                press(WIN)
                field.pump(0.08)
                opened += start_menu()
            got = self.asked(WINDOWS_KEY, 20)
            self.say("touche Windows seule : entendue 20 fois, menu Démarrer jamais ouvert", got == 20 and opened == 0, f"{got}/20, menu {opened} fois")
            self.say("elle ne reste pas enfoncée", not held(), held())
            press(WIN, R)
            run = wait(4, lambda: user.GetForegroundWindow() != field.window and program(user.GetForegroundWindow())[1] == "explorer.exe")
            press(ESCAPE)
            got = self.asked(WINDOWS_KEY, 21, 0.5)
            self.say("Win+R reste celui de Windows", run is not None and got == 20, f"ouvert en {run} ms, {got} demandes")
        for name in ("LeagueClient.exe", "RiotClientServices.exe", "VALORANT-Win64-Shipping.exe"):
            game = self.fake(name)
            gone = wait(4, lambda: not self.hooked())
            self.close(game)
            back = wait(4, self.hooked)
            self.say(f"{name} en arrière-plan : crochet retiré, puis remis", gone is not None and back is not None, f"{gone} ms, {back} ms")
        code = self.quit()
        self.say("fermeture : crochet retiré, touches libres", code == 0 and not self.hooked() and not held(), held())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder")
    parser.add_argument("--hook", action="store_true")
    parser.add_argument("--only", default="")
    options = parser.parse_args()
    check = Check(os.path.abspath(options.folder), options)
    if session.ours() or os.path.exists(check.config) or not check.free():
        print("Azuria tourne, a une configuration, ou le raccourci est pris :", session.ours(), os.path.exists(check.config))
        return 2
    if options.hook and any(name.startswith(("vgc", "vgtray", "easyanticheat", "beservice")) for name, *_ in session.processes()):
        print("un anti-triche tourne sur ce PC : pas de crochet clavier ici")
        return 2
    try:
        for name in ("shortcut", "killed", "taken", "rules", "idle", "windows_key"):
            if any(word in name for word in options.only.split(",")):
                try:
                    getattr(check, name)()
                except Exception as error:  # l'essai suivant repart de zéro
                    check.say(name, False, repr(error))
                    if check.process.poll() is None:
                        check.quit()
    finally:
        for other in check.others:
            if other.poll() is None:
                check.close(other)
        for key in (SPACE, ALTGR, ALT, CTRL, WIN):
            if user.GetAsyncKeyState(key) & 0x8000:
                send(key, up=True)
        if session.ours():
            check.quit()
        if os.path.exists(check.config):
            os.remove(check.config)
        shutil.rmtree(check.work, ignore_errors=True)
    print(f"{len(check.failed)} en échec", *check.failed, sep="\n  ")
    return int(bool(check.failed))


if __name__ == "__main__":
    sys.exit(main())
