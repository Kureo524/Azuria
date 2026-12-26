"""Joue la vraie session d'Azuria : lancer, quitter, tuer, bloquer, et vérifier que le bureau de Windows est rendu.

    python session_check.py DOSSIER [--cycles N] [--only MOT,MOT] [--keyboard] [--explorer]

DOSSIER contient azuria.exe et azuria-recovery.exe (paquet, ou target\\release avec Qt dans le PATH). Les barres des tâches
clignotent pendant l'essai, et les fenêtres maximisées changent de taille avec elles.
`--keyboard` tape le vrai raccourci de secours : en administrateur, si la fenêtre active l'est. `--explorer` redémarre l'Explorateur : machine jetable seulement (CI).
Code 0 si tout est bon. Quoi qu'il arrive, le bureau est rendu à la fin.
"""
import argparse
import ctypes as C
import ctypes.wintypes as W
import json
import os
import statistics
import subprocess
import sys
import time
import winreg

sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
user, kernel, ntdll = C.WinDLL("user32", use_last_error=True), C.WinDLL("kernel32", use_last_error=True), C.WinDLL("ntdll")
shell = C.WinDLL("shell32")
shell.SHAppBarMessage.restype = C.c_size_t
user.SetProcessDpiAwarenessContext(C.c_void_p(-4))
user.FindWindowExW.restype = user.FindWindowW.restype = user.MonitorFromWindow.restype = C.c_void_p
kernel.OpenProcess.restype = kernel.OpenThread.restype = kernel.CreateToolhelp32Snapshot.restype = C.c_void_p
HIDE, SHOW, WM_ENDSESSION, WM_SETTINGCHANGE = 0, 8, 0x16, 0x1A
HOT_KEY = (0x11, 0x12, 0x10, 0x08)  # Ctrl, Alt, Maj, Retour arrière


class MonitorInfo(C.Structure):
    _fields_ = [("size", W.DWORD), ("bounds", W.RECT), ("work", W.RECT), ("flags", W.DWORD), ("name", C.c_wchar * 32)]


class Entry(C.Structure):
    _fields_ = [("size", W.DWORD), ("usage", W.DWORD), ("pid", W.DWORD), ("heap", C.c_size_t), ("module", W.DWORD),
                ("threads", W.DWORD), ("parent", W.DWORD), ("base", C.c_long), ("flags", W.DWORD), ("name", C.c_wchar * 260)]


class ThreadEntry(C.Structure):
    _fields_ = [("size", W.DWORD), ("usage", W.DWORD), ("thread", W.DWORD), ("owner", W.DWORD), ("base", C.c_long),
                ("delta", C.c_long), ("flags", W.DWORD)]


class Unique(C.Structure):
    _fields_ = [("pid", W.DWORD), ("start", W.FILETIME)]


def recorded():
    """Le masquage automatique enregistré par l'Explorateur : 2 normal, 3 actif. Lecture seule."""
    path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3"
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path) as key:
        return winreg.QueryValueEx(key, "Settings")[0][8]


def edges(r):
    return r.left, r.top, r.right, r.bottom


def screens():
    found = {}
    kind = C.WINFUNCTYPE(C.c_int, C.c_void_p, C.c_void_p, C.c_void_p, C.c_ssize_t)

    def add(monitor, *_):
        info = MonitorInfo(size=C.sizeof(MonitorInfo))
        user.GetMonitorInfoW(C.c_void_p(monitor), C.byref(info))
        found[info.name] = edges(info.bounds), edges(info.work)
        return 1

    user.EnumDisplayMonitors(None, None, kind(add), 0)
    return found


def bars():
    found = []
    for name in ("Shell_TrayWnd", "Shell_SecondaryTrayWnd"):
        bar = None
        while bar := user.FindWindowExW(None, C.c_void_p(bar), name, None):
            found.append(bar)
    return found


def visible(window):
    return bool(user.IsWindowVisible(C.c_void_p(window)))


class AppBar(C.Structure):
    _fields_ = [("size", W.DWORD), ("window", C.c_void_p), ("message", W.UINT), ("edge", W.UINT), ("place", W.RECT),
                ("state", C.c_ssize_t)]


def auto_hide(on=None):
    """Le masquage automatique de Windows ; avec un argument, le change."""
    data = AppBar(size=C.sizeof(AppBar), window=next(iter(bars()), None), state=int(bool(on)))
    if on is not None:
        shell.SHAppBarMessage(10, C.byref(data))
    return bool(shell.SHAppBarMessage(4, C.byref(data)) & 1)


def desktop():
    return [visible(bar) for bar in bars()], auto_hide(), {name: work for name, (_, work) in screens().items()}


def hidden():
    """Barres cachées, et leur place libre."""
    return bool(bars()) and not any(map(visible, bars())) and auto_hide() and all(b == w for b, w in screens().values())


def processes():
    snapshot = C.c_void_p(kernel.CreateToolhelp32Snapshot(2, 0))
    entry, found = Entry(size=C.sizeof(Entry)), []
    more = kernel.Process32FirstW(snapshot, C.byref(entry))
    while more:
        found.append((entry.name.lower(), entry.pid, entry.parent))
        more = kernel.Process32NextW(snapshot, C.byref(entry))
    kernel.CloseHandle(snapshot)
    return found


def ours():
    return [p for p in processes() if p[0] in ("azuria.exe", "azuria-recovery.exe")]


def wait(within, condition):
    """Millisecondes avant que la condition soit vraie, ou None."""
    begun = time.perf_counter()
    while time.perf_counter() - begun < within:
        if condition():
            return (time.perf_counter() - begun) * 1000
        time.sleep(0.002)
    return None


def state():
    return os.path.join(os.environ["LOCALAPPDATA"], "Azuria", "barres.json")


def steady(within, condition, during=0.3):
    """Comme `wait`, mais la condition doit tenir : l'Explorateur remontre parfois ses barres un instant."""
    begun = time.perf_counter()
    while time.perf_counter() - begun < within:
        if (at := wait(within, condition)) is None:
            return None
        if wait(during, lambda: not condition()) is None:
            return at
    return None


def owner():
    """Le processus à qui est l'état gardé, ou None."""
    try:
        with open(state(), encoding="utf-8") as file:
            return int(json.load(file)["owner"].split("-")[0])
    except (OSError, ValueError):
        return None


def kill(*pids):
    """Tous à la fois : les poignées sont ouvertes d'avance."""
    handles = [C.c_void_p(kernel.OpenProcess(1, False, pid)) for pid in pids]
    for handle in handles:
        kernel.TerminateProcess(handle, 9)
        kernel.CloseHandle(handle)


def press(keys):
    for key, up in [(k, 0) for k in keys] + [(k, 2) for k in reversed(keys)]:
        user.keybd_event(key, 0, up, 0)
        time.sleep(0.015)


class Explorer:
    """Le fil des barres : Azuria ne doit ni le charger, ni le bloquer. Au premier signe, le banc s'arrête."""
    def cpu(self):
        thread = user.GetWindowThreadProcessId(C.c_void_p(bars()[0]), None)
        handle, times = C.c_void_p(kernel.OpenThread(0x40, False, thread)), [W.FILETIME() for _ in range(4)]
        kernel.GetThreadTimes(handle, *map(C.byref, times))
        kernel.CloseHandle(handle)
        return sum(t.dwHighDateTime << 32 | t.dwLowDateTime for t in times[2:]) / 1e4

    def calm(self, within=5):
        """Attend qu'il ait fini ; faux s'il travaille encore, ou ne répond plus, après le délai."""
        last, still, begun = self.cpu(), 0, time.perf_counter()
        while time.perf_counter() - begun < within:
            time.sleep(0.05)
            now = self.cpu()
            still = still + 1 if now - last < 5 else 0
            last = now
            if still >= 6 and not user.IsHungAppWindow(C.c_void_p(bars()[0])):
                return True
        return False


class Overloaded(Exception):
    pass


class Check:
    def __init__(self, folder, options):
        self.azuria, self.recovery = (os.path.join(folder, name) for name in ("azuria.exe", "azuria-recovery.exe"))
        self.options, self.failed, self.log = options, [], open(os.path.join(os.environ["TEMP"], f"azuria-check-{os.getpid()}.log"), "w+b")
        self.before = desktop()
        self.explorer = Explorer()

    def say(self, name, ok, detail=""):
        print("ok" if ok else "KO", name, "|", detail)
        if not ok:
            self.failed.append(name)

    def start(self):
        self.process = subprocess.Popen([self.azuria], stderr=self.log)
        if steady(6, lambda: hidden() and owner() == self.process.pid and len(ours()) == 3) is None:
            raise RuntimeError(f"Azuria ne masque pas les barres : {desktop()}, {ours()}")
        return self.process.pid

    def guards(self):
        """Le gardien du raccourci, enfant d'Azuria, puis l'autre."""
        both = [(pid, parent == self.process.pid) for name, pid, parent in ours() if name == "azuria-recovery.exe"]
        return [pid for pid, child in sorted(both, key=lambda g: not g[1])]

    def back(self, within=5):
        return steady(within, lambda: desktop() == self.before and not os.path.exists(state()))

    def ended(self):
        self.process.wait(10)
        return wait(10, lambda: not ours()) is not None

    def run(self, program, *arguments):
        return subprocess.run([program, *arguments], stderr=self.log, timeout=30).returncode

    def quit(self):
        return self.run(self.azuria, "--quit")

    # --- Les essais ---------------------------------------------------------------------------------------------------

    def cycles(self):
        quits, kills, clean = [], [], 0
        for i in range(self.options.cycles):
            pid = self.start()
            if i % 2:
                kill(pid)
                kills.append(self.back())
            else:
                code = self.quit()
                quits.append(self.back(2) if code == 0 else None)
            clean += self.ended()
        for name, times in (("sorties normales", quits), ("Azuria tuée", kills)):
            good = [t for t in times if t is not None]
            detail = f"{len(good)}/{len(times)}, médiane {statistics.median(good or [-1]):.0f} ms, max {max(good or [-1]):.0f} ms"
            self.say(f"{name} : bureau d'avant rendu", len(good) == len(times), detail)
        self.say("aucun programme ne reste", clean == self.options.cycles, f"{clean}/{self.options.cycles}")

    def second(self):
        self.start()
        code = self.run(self.azuria)
        self.say("seconde Azuria : refusée, rien ne change", code == 3 and hidden() and len(ours()) == 3, code)
        self.quit()
        self.ended()

    def guard_killed(self):
        for rank, name in enumerate(("gardien du raccourci", "second gardien")):
            pid = self.start()
            old = self.guards()[rank]
            kill(old)
            again = wait(5, lambda: len(self.guards()) == 2 and old not in self.guards())
            kept = hidden()
            time.sleep(0.2)
            kill(pid)
            self.say(f"{name} tué : remplacé, puis Azuria tuée : rendu", again and kept and self.back(), f"{again} ms")
            self.ended()

    def pairs(self):
        for rank, name in enumerate(("gardien du raccourci", "second gardien")):
            times = []
            for _ in range(5):
                pid = self.start()
                kill(self.guards()[rank], pid)
                times.append(self.back())
                self.ended()
            self.say(f"Azuria et le {name} tués ensemble : rendu par l'autre", None not in times, f"{len(times)} fois, max {max(t or -1 for t in times):.0f} ms")
        pid = self.start()
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)
        self.say("Azuria et tous ses enfants arrêtés : rendu", self.back() is not None)
        self.ended()

    def all_killed(self):
        for name, repair in (("secours manuel", lambda: self.run(self.recovery)), ("lancement suivant", None)):
            stranded = False
            for _ in range(10):
                pid = self.start()
                kill(*self.guards(), pid)
                self.process.wait()
                time.sleep(0.3)
                if stranded := hidden() and not ours():
                    break
                self.ended()
            if repair:
                code = repair()
            else:
                self.start()
                code = self.quit()
            self.say(f"les trois tués ensemble, puis {name} : rendu", stranded and code == 0 and self.back(), f"restées masquées : {stranded}, code {code}")
            self.ended()

    def crossed(self):
        good = 0
        for _ in range(8):
            kill(self.start())
            self.process.wait()
            self.process = subprocess.Popen([self.azuria], stderr=self.log)
            up = steady(6, lambda: owner() == self.process.pid and hidden())
            good += up is not None and hidden() and owner() == self.process.pid and len(self.guards()) == 2
            self.quit()
            good -= self.back() is None
            self.ended()
        self.say("tuée puis relancée aussitôt : la nouvelle session tient", good == 8, f"{good}/8")

    def frozen(self):
        ways = [("secours manuel", lambda: self.run(self.recovery))]
        if self.options.keyboard:
            ways.append(("raccourci de secours tapé au clavier", lambda: press(HOT_KEY)))
        for name, rescue in ways:
            handle = C.c_void_p(kernel.OpenProcess(0x800, False, self.start()))
            ntdll.NtSuspendProcess(handle)
            kernel.CloseHandle(handle)
            time.sleep(0.2)
            still = hidden()
            rescue()
            self.say(f"Azuria bloquée, {name} : rendu", still and self.back() is not None)
            self.ended()

    def half_frozen(self):
        """L'interface seule est figée : le fil du cadre obéit encore, sa fenêtre disparaît, le programme reste."""
        pid = self.start()
        snapshot = C.c_void_p(kernel.CreateToolhelp32Snapshot(4, 0))
        entry, first = ThreadEntry(size=C.sizeof(ThreadEntry)), None
        more = kernel.Thread32First(snapshot, C.byref(entry))
        while more and first is None:
            first = entry.thread if entry.owner == pid else None
            more = kernel.Thread32Next(snapshot, C.byref(entry))
        kernel.CloseHandle(snapshot)
        thread = C.c_void_p(kernel.OpenThread(2, False, first))
        kernel.SuspendThread(thread)
        kernel.CloseHandle(thread)
        code = self.run(self.recovery)
        self.say("interface d'Azuria figée, secours manuel : fermée et rendue", code == 0 and self.back() is not None and self.ended(), code)

    def own_choice(self):
        """Le masquage automatique était déjà choisi par l'utilisateur."""
        before = self.before
        auto_hide(True)
        time.sleep(1)
        self.before = desktop()
        try:
            self.start()
            self.quit()
            kept = self.back() is not None and self.ended()
            self.start()
            code = self.run(self.recovery)
            rescued = code == 0 and self.back() is not None and self.ended()
            alone = self.run(self.recovery) == 0 and self.back() is not None
            self.say("masquage automatique de l'utilisateur : gardé après --quit, le secours, et le secours seul", kept and rescued and alone, f"{kept}, {rescued}, {alone}")
        finally:
            auto_hide(False)
            self.before = before
            self.back()

    def manual(self):
        self.start()
        code = self.run(self.recovery)
        self.say("secours manuel pendant une session : fermée et rendue", code == 0 and self.back() is not None and self.ended(), code)
        self.say("secours manuel sans session : sans effet", self.run(self.recovery) == 0 and desktop() == self.before)

    def refused(self):
        """Pas de gardien prêt : rien n'est masqué, Azuria sert quand même."""
        def launched():
            process = subprocess.Popen([self.azuria], stderr=self.log)
            seen = wait(3, lambda: desktop() != self.before)
            alive, code = process.poll() is None, self.quit()
            self.process = process
            return seen is None and alive and code == 0 and self.ended() and not os.path.exists(state())

        taken = user.RegisterHotKey(None, 9, 7, 0x08)
        # Le raccourci est à ce programme : un premier gardien ne peut pas se dire prêt.
        self.say("raccourci de secours déjà pris : barres laissées", taken and launched())
        user.UnregisterHotKey(None, 9)
        os.rename(self.recovery, self.recovery + ".absent")
        try:
            self.say("programme de secours absent : barres laissées", launched())
        finally:
            os.rename(self.recovery + ".absent", self.recovery)

    def already_hidden(self):
        bar, before = bars()[-1], self.before
        user.ShowWindow(C.c_void_p(bar), HIDE)
        self.before = desktop()
        try:
            kill(self.start())
            kept = self.back()
            self.ended()
            self.say("barre déjà masquée avant Azuria : elle le reste", kept is not None)
        finally:
            user.ShowWindow(C.c_void_p(bar), SHOW)
            self.before = before

    def shown_by_others(self):
        self.start()
        times = []
        for _ in range(10):
            for bar in bars():
                user.ShowWindow(C.c_void_p(bar), SHOW)
            times.append(wait(3, hidden))
            time.sleep(0.05)
        self.say("barre remontrée par un autre programme : masquée à nouveau", None not in times, f"max {max(t or -1 for t in times):.0f} ms")
        seen, spent = 0, self.explorer.cpu()
        for _ in range(3):
            user.SendNotifyMessageW(0xFFFF, WM_SETTINGCHANGE, 0x2F, 0)
            seen += wait(1, lambda: not hidden()) is not None
            self.explorer.calm()
        self.say("réglages de Windows annoncés : barres toujours masquées", wait(3, hidden) is not None, f"l'Explorateur a réagi {seen} fois sur 3, {self.explorer.cpu() - spent:.0f} ms de calcul")
        self.quit()
        self.say("... et rendue", self.back() is not None)
        self.ended()

    def end_session(self):
        self.start()
        window = C.c_void_p(user.FindWindowW("Azuria.Session", None))
        user.SendMessageTimeoutW(window, WM_ENDSESSION, C.c_size_t(1), C.c_ssize_t(0), 2, 2000, None)
        done = self.back()
        time.sleep(0.5)
        self.say("fin de session Windows (message simulé) : rendu, et rien n'est masqué ensuite", done and desktop() == self.before)
        self.quit()
        self.ended()

    def maximized(self):
        import tkinter
        window = tkinter.Tk()
        window.title("Essai Azuria")
        name, (bounds, work) = sorted(screens().items())[-1]
        window.geometry(f"300x200+{bounds[0] + 100}+{bounds[1] + 100}")
        window.update()
        window.state("zoomed")
        handle = C.c_void_p(user.GetAncestor(window.winfo_id(), 2))

        def place():
            window.update()
            r = W.RECT()
            user.GetWindowRect(handle, C.byref(r))
            return edges(r)

        wait(1, lambda: place() is None)
        first = place()
        pid = self.start()
        border = work[0] - first[0]
        full = bounds[0] - border, bounds[1] - border, bounds[2] + border, bounds[3] + border
        grown = wait(2, lambda: place() == full)
        kill(pid)
        returned = self.back() is not None and wait(2, lambda: place() == first) is not None
        self.say("fenêtre maximisée : prend la place de la barre, puis la rend", grown is not None and returned, f"{first} -> {full} -> {place()}")
        window.destroy()
        self.ended()

    def explorer_process(self):
        owner = W.DWORD()
        user.GetWindowThreadProcessId(C.c_void_p(next(iter(bars()), None)), C.byref(owner))
        return owner.value

    def new_bars(self, old):
        """Attend les barres d'un autre Explorateur ; le lance si Windows ne le fait pas."""
        def there():
            now = bars()
            return now and now[0] != old
        if wait(15, there) is None:
            os.startfile("explorer.exe")
            wait(30, there)

    def kill_explorer(self, *others):
        old = bars()[0]
        kill(*others, self.explorer_process())
        self.new_bars(old)

    def close_explorer(self):
        """Fermeture propre puis relance, par le Restart Manager, comme un installateur."""
        manager, session, key, old = C.WinDLL("rstrtmgr"), W.DWORD(), C.create_unicode_buffer(33), bars()[0]
        process, times = Unique(pid=self.explorer_process()), [W.FILETIME() for _ in range(3)]
        handle = C.c_void_p(kernel.OpenProcess(0x1000, False, process.pid))
        kernel.GetProcessTimes(handle, C.byref(process.start), *map(C.byref, times))
        kernel.CloseHandle(handle)
        done = [manager.RmStartSession(C.byref(session), 0, key),
                manager.RmRegisterResources(session, 0, None, 1, C.byref(process), 0, None),
                manager.RmShutdown(session, 0, None), manager.RmRestart(session, 0, None), manager.RmEndSession(session)]
        self.new_bars(old)
        if any(done):
            raise RuntimeError(f"Restart Manager : {done}")

    def explorer_restarted(self):
        if not self.options.explorer:
            return
        setting = recorded()
        for name, restart in (("tué", self.kill_explorer), ("fermé proprement", self.close_explorer)):
            self.start()
            restart()
            new = steady(40, hidden, 3)
            self.say(f"Explorateur {name} : nouvelles barres masquées", new is not None, f"{new} ms")
            self.say("... et le réglage de l'utilisateur est intact", recorded() == setting, f"{setting} -> {recorded()}")
            self.quit()
            self.say("... et tout est rendu", self.back() is not None, desktop())
            self.ended()
        # Le pire cas : plus personne pour rendre le bureau.
        pid = self.start()
        self.kill_explorer(pid, *self.guards())
        same = steady(20, lambda: desktop() == self.before, 8)
        self.say("tout tué, Explorateur compris : il revient avec les barres d'avant", same is not None and not ours(), desktop())
        self.say("... et le secours manuel efface l'état resté", self.run(self.recovery) == 0 and self.back() is not None)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder")
    parser.add_argument("--cycles", type=int, default=20)
    parser.add_argument("--only", default="")
    parser.add_argument("--keyboard", action="store_true")
    parser.add_argument("--explorer", action="store_true")
    options = parser.parse_args()
    check = Check(os.path.abspath(options.folder), options)
    if ours() or os.path.exists(state()) or True not in check.before[0]:
        print("une session d'Azuria est déjà là, ou aucune barre n'est visible :", ours(), check.before)
        return 2
    print("bureau d'avant :", check.before)
    tests = ("cycles", "second", "guard_killed", "pairs", "all_killed", "crossed", "frozen", "half_frozen",
             "own_choice", "manual", "refused", "already_hidden", "shown_by_others", "end_session", "maximized", "explorer_restarted")
    try:
        for name in tests:
            if any(word in name for word in options.only.split(",")):
                begun, spent = time.perf_counter(), check.explorer.cpu()
                try:
                    getattr(check, name)()
                except Exception as error:  # l'essai suivant repart d'un bureau rendu
                    check.say(name, False, repr(error))
                    check.run(check.recovery)
                    wait(5, lambda: not ours())
                took = time.perf_counter() - begun
                calm = check.explorer.calm()
                print(f"   ({name} : {took:.1f} s, Explorateur {max(0, check.explorer.cpu() - spent):.0f} ms de calcul)")
                if not calm:
                    raise Overloaded("l'Explorateur est surchargé : arrêt du banc")
    except Overloaded as error:
        check.say("Explorateur", False, error)
    finally:
        if ours() or desktop() != check.before:
            check.say("bureau d'avant à la fin", False, f"{desktop()} {ours()}")
            check.run(check.recovery)
    check.log.seek(0)
    print("--- messages d'Azuria\n" + check.log.read().decode("utf-8", "replace"))
    check.log.close()
    os.remove(check.log.name)
    print(f"{len(check.failed)} en échec", *check.failed, sep="\n  ")
    return int(bool(check.failed))


if __name__ == "__main__":
    sys.exit(main())
