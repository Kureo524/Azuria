//! Touche Windows seule : crochet clavier bas niveau minimal, réversible, retiré selon l'application au premier plan.
//!
//!   winkey.exe --watch [regles.json]    à essayer à la main : écrit ce qui se passe, n'ouvre rien ; Ctrl+C pour sortir
//!   winkey.exe --auto                   banc : envoie de vraies touches (session inoccupée seulement), JSON en sortie
//!
//! Le crochet reste dans ce processus (Windows l'appelle chez nous, rien n'est chargé ailleurs). Il ne lit que le code
//! de la touche, n'enregistre rien, et ne retient qu'un seul événement : le relâchement de Windows seule.

use s3_session::{Context, Mode, Policy, Verdict, WinKey};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const OURS: usize = 0x415A_5553; // signe nos propres événements
const MASK: VIRTUAL_KEY = VIRTUAL_KEY(0xE8); // code non attribué : aucun effet, mais Windows ne voit plus « Windows seule »
const WM_APPLY: u32 = WM_APP + 1; // un ordre attend dans la file

static LAUNCHER: AtomicUsize = AtomicUsize::new(0); // ouvertures demandées par la touche Windows
static SHORTCUT: AtomicUsize = AtomicUsize::new(0); // ouvertures demandées par Ctrl+Alt+Espace
static HOOKED: AtomicBool = AtomicBool::new(false);
static CALLS: Mutex<Vec<u32>> = Mutex::new(Vec::new()); // durée de chaque appel, en nanosecondes

thread_local!(static KEY: RefCell<WinKey> = RefCell::new(WinKey::default()));

fn key(vk: VIRTUAL_KEY, up: bool, tag: usize) -> INPUT {
    let dw_flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: dw_flags, dwExtraInfo: tag, ..Default::default() } } }
}

unsafe extern "system" fn hook_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let start = Instant::now();
    if code == HC_ACTION as i32 {
        // SAFETY: pour HC_ACTION, lParam pointe sur un KBDLLHOOKSTRUCT valide pendant l'appel.
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let verdict = KEY.with(|s| s.borrow_mut().on_key(k.vkCode as u16, down, k.dwExtraInfo == OURS));
        if let Verdict::OpenLauncher { key: vk } = verdict {
            let release = [key(MASK, false, OURS), key(MASK, true, OURS), key(VIRTUAL_KEY(vk), true, OURS)];
            let sent = unsafe { SendInput(&release, size_of::<INPUT>() as i32) };
            if sent == 3 {
                LAUNCHER.fetch_add(1, SeqCst);
                record(start);
                return LRESULT(1);
            }
            // Envoi refusé ou partiel : on laisse passer le vrai relâchement (Windows n'est jamais laissée enfoncée), et
            // on relâche la touche neutre si elle seule est partie.
            if sent == 1 {
                unsafe { SendInput(&release[1..2], size_of::<INPUT>() as i32) };
            }
        }
    }
    record(start);
    unsafe { CallNextHookEx(None, code, w, l) }
}

fn record(start: Instant) {
    // `try_lock` : le crochet n'attend jamais personne.
    if let Ok(mut v) = CALLS.try_lock()
        && v.len() < v.capacity()
    {
        v.push(start.elapsed().as_nanos() as u32);
    }
}

/// Fil dédié, comme le recommande Microsoft : il ne fait que tenir le crochet et le raccourci de secours.
struct Keys {
    thread_id: u32,
    orders: mpsc::Sender<(Mode, mpsc::Sender<bool>)>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Keys {
    fn start() -> Self {
        let (orders, inbox) = mpsc::channel::<(Mode, mpsc::Sender<bool>)>();
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::spawn(move || unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE); // crée la file
            let _ = tx.send(GetCurrentThreadId());
            let mut hook: Option<(HHOOK, Instant)> = None;
            let mut shortcut = false;
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_HOTKEY {
                    SHORTCUT.fetch_add(1, SeqCst);
                }
                for (mode, ack) in inbox.try_iter() {
                    let want_hook = mode == Mode::Full;
                    // Windows retire en silence un crochet jugé trop lent. On le renouvelle donc chaque minute, quand
                    // aucune touche n'est enfoncée ; jamais à chaque changement de fenêtre.
                    let renew = hook.is_some_and(|h| h.1.elapsed() > Duration::from_secs(60)) && KEY.with(|k| k.borrow().idle());
                    if let Some((h, _)) = hook
                        && (!want_hook || renew)
                    {
                        match UnhookWindowsHookEx(h) {
                            Ok(()) => hook = None,
                            // Windows l'avait déjà retiré de lui-même : il n'existe plus.
                            Err(e) if e.code() == ERROR_INVALID_HOOK_HANDLE.to_hresult() => hook = None,
                            Err(_) => {} // gardé : on ne prétend jamais l'avoir retiré
                        }
                    }
                    if want_hook && hook.is_none() {
                        hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(GetModuleHandleW(None).unwrap_or_default().into()), 0)
                            .ok()
                            .map(|h| (h, Instant::now()));
                        // Après l'installation : un relâchement survenu entre-temps sera livré au crochet (il ne tourne que
                        // quand ce fil lit ses messages), alors que l'ordre inverse pouvait le perdre.
                        KEY.with(|k| *k.borrow_mut() = WinKey::resume(|vk| GetAsyncKeyState(vk as i32) < 0));
                    }
                    HOOKED.store(hook.is_some(), SeqCst);
                    let want_shortcut = mode != Mode::Off;
                    if want_shortcut && !shortcut {
                        shortcut = RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32).is_ok();
                    } else if !want_shortcut && shortcut {
                        shortcut = UnregisterHotKey(None, 1).is_err();
                    }
                    let _ = ack.send(hook.is_some() == want_hook && shortcut == want_shortcut);
                }
            }
            if let Some((h, _)) = hook {
                let _ = UnhookWindowsHookEx(h);
            }
            let _ = UnregisterHotKey(None, 1);
            HOOKED.store(false, SeqCst);
        });
        Self { thread_id: rx.recv().expect("fil des touches"), orders, thread: Some(thread) }
    }

    /// Attend la confirmation : `true` veut dire que le mode est **réellement** en place.
    fn apply(&self, mode: Mode) -> bool {
        let (ack, done) = mpsc::channel();
        self.orders.send((mode, ack)).is_ok()
            && unsafe { PostThreadMessageW(self.thread_id, WM_APPLY, WPARAM(0), LPARAM(0)) }.is_ok()
            && done.recv_timeout(Duration::from_millis(500)) == Ok(true)
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

// --- Contexte : application au premier plan, plein écran, jeux en cours ------------------------------------------------

/// Noms des processus, par PID : la liste publique du système. Aucun processus n'est ouvert, ni jeu, ni anti-triche.
fn processes() -> Option<Vec<(u32, String)>> {
    let mut out = Vec::with_capacity(400);
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut next = Process32FirstW(s, &mut e);
        while next.is_ok() {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            next = Process32NextW(s, &mut e);
        }
        let _ = CloseHandle(s);
        complete(next).then_some(out)
    }
}

/// Une liste interrompue par une erreur n'est pas une liste : le jeu protégé est peut-être dans la partie manquante.
fn complete(end: Result<()>) -> bool {
    end.is_err_and(|e| e.code() == ERROR_NO_MORE_FILES.to_hresult())
}

fn name_of(list: &[(u32, String)], pid: u32) -> Option<&str> {
    list.iter().find(|p| p.0 == pid).map(|p| p.1.as_str())
}

fn pid_of(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

fn exe_of(pid: u32) -> String {
    processes().and_then(|l| name_of(&l, pid).map(String::from)).unwrap_or_default()
}

fn fullscreen(h: HWND) -> bool {
    unsafe {
        let (mut r, mut mi) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        if GetWindowRect(h, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            return true; // dans le doute, on suppose le plein écran
        }
        let mut class = [0u16; 32];
        let n = GetClassNameW(h, &mut class) as usize;
        let desktop = matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW");
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom && !desktop
    }
}

fn mode_now(policy: &Policy) -> (Mode, String) {
    let h = unsafe { GetForegroundWindow() };
    let list = processes();
    let names: Option<Vec<String>> = list.as_ref().map(|l| l.iter().map(|p| p.1.clone()).collect());
    let exe = list.as_ref().filter(|_| !h.is_invalid()).and_then(|l| name_of(l, pid_of(h))).map(String::from);
    let mode = policy.decide(&Context { foreground: exe.as_deref(), fullscreen: !h.is_invalid() && fullscreen(h), running: names.as_deref() });
    (mode, exe.unwrap_or_else(|| "?".into()))
}

static WATCHER: AtomicU32 = AtomicU32::new(0);
static EVALUATIONS: Mutex<Vec<u32>> = Mutex::new(Vec::new()); // durée de chaque évaluation, en microsecondes

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    let _ = unsafe { PostThreadMessageW(WATCHER.load(SeqCst), WM_APP, WPARAM(0), LPARAM(0)) };
}

/// Applique les règles : à chaque changement de premier plan, et toutes les secondes, car un jeu peut démarrer en arrière-
/// plan ou passer en plein écran sans changer de fenêtre. C'est le seul réveil périodique ; son coût est mesuré.
struct Watcher(Option<std::thread::JoinHandle<()>>);

impl Watcher {
    fn start(policy: Policy, on_change: impl Fn(Mode, &str) + Send + 'static) -> Self {
        let (ready, started) = mpsc::channel();
        let thread = std::thread::spawn(move || unsafe {
            let keys = Keys::start();
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
            WATCHER.store(GetCurrentThreadId(), SeqCst);
            let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
            let timer = SetTimer(None, 0, 1000, None);
            // Sans surveillance complète, on ne saurait pas qu'un jeu arrive : aucun crochet.
            let blind = hook.is_invalid() || timer == 0;
            let mut last = None;
            let mut evaluate = || {
                let start = Instant::now();
                let (mode, exe) = if blind { (Mode::Off, "?".into()) } else { mode_now(&policy) };
                let applied = keys.apply(mode);
                if let Ok(mut v) = EVALUATIONS.lock()
                    && v.len() < v.capacity()
                {
                    v.push(start.elapsed().as_micros() as u32);
                }
                // Seul un mode confirmé est annoncé ; sinon on réessaie à la prochaine évaluation, dans la seconde.
                if !applied {
                    eprintln!("mode {mode:?} demandé, non confirmé par Windows");
                    last = None;
                } else if last != Some((mode, exe.clone())) {
                    on_change(mode, &exe);
                    last = Some((mode, exe));
                }
            };
            evaluate();
            let _ = ready.send(());
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                match msg.message {
                    WM_APP | WM_TIMER => evaluate(),
                    _ => {
                        DispatchMessageW(&msg); // livre l'événement de premier plan
                    }
                }
            }
            let _ = UnhookWinEvent(hook);
            let _ = KillTimer(None, timer);
        });
        let _ = started.recv();
        Self(Some(thread))
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(WATCHER.load(SeqCst), WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(t) = self.0.take() {
            let _ = t.join();
        }
    }
}

fn watch(path: Option<&String>) {
    let text = path.map(|p| std::fs::read_to_string(p).expect("règles")).unwrap_or_else(|| include_str!("../regles-touches.json").into());
    let policy = Policy::parse(&text).unwrap_or_else(|e| panic!("{e}"));
    let _watcher = Watcher::start(policy, |mode, exe| println!("premier plan : {exe} -> {mode:?}"));
    let mut seen = (0, 0);
    loop {
        std::thread::sleep(Duration::from_millis(200)); // affichage seulement
        let now = (LAUNCHER.load(SeqCst), SHORTCUT.load(SeqCst));
        if now != seen {
            println!("launcher demandé (touche Windows : {}, Ctrl+Alt+Espace : {})", now.0, now.1);
            seen = now;
        }
    }
}

// --- Banc --------------------------------------------------------------------------------------------------------------

/// Touches de « l'utilisateur » : sans notre signature, donc traitées comme de vraies frappes.
fn press(keys: &[VIRTUAL_KEY]) {
    let mut v: Vec<INPUT> = keys.iter().map(|k| key(*k, false, 0)).collect();
    v.extend(keys.iter().rev().map(|k| key(*k, true, 0)));
    for i in v {
        unsafe { SendInput(&[i], size_of::<INPUT>() as i32) };
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn wait(ms: u64, cond: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    cond()
}

fn start_menu_open() -> bool {
    let exe = exe_of(pid_of(unsafe { GetForegroundWindow() })).to_lowercase();
    exe.starts_with("startmenuexperiencehost") || exe.starts_with("searchhost") || exe.starts_with("searchapp")
}

fn close_start_menu() {
    if start_menu_open() {
        press(&[VK_ESCAPE]);
        wait(1500, || !start_menu_open());
    }
}

/// Boîtes de dialogue visibles de l'Explorateur : « Exécuter » en fait partie.
fn run_dialogs() -> Vec<isize> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let mut class = [0u16; 16];
        let n = unsafe { GetClassNameW(h, &mut class) } as usize;
        if String::from_utf16_lossy(&class[..n]) == "#32770" && unsafe { IsWindowVisible(h) }.as_bool() && exe_of(pid_of(h)).eq_ignore_ascii_case("explorer.exe") {
            unsafe { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize) };
        }
        true.into()
    }
    let mut found = Vec::new();
    let _ = unsafe { EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize)) };
    found
}

fn auto() -> bool {
    let mut checks: Vec<(&str, bool, String)> = Vec::new();
    CALLS.lock().unwrap().reserve(20_000);
    let keys = Keys::start();
    let set = |mode: Mode| assert!(keys.apply(mode), "mode non confirmé");
    let stuck = || [VK_LWIN, VK_RWIN, MASK].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
    let count = || LAUNCHER.load(SeqCst);

    // Témoin : sans crochet, la touche Windows ouvre bien le menu Démarrer. Sinon, la suite ne prouverait rien.
    set(Mode::Off);
    press(&[VK_LWIN]);
    let control = wait(3000, start_menu_open);
    checks.push(("témoin : sans crochet, le menu Démarrer s'ouvre", control, exe_of(pid_of(unsafe { GetForegroundWindow() }))));
    close_start_menu();

    set(Mode::Full);
    let (mut opened_start, mut stuck_after) = (0, 0);
    for _ in 0..20 {
        press(&[VK_LWIN]);
        std::thread::sleep(Duration::from_millis(30));
        stuck_after += stuck() as usize;
        opened_start += wait(250, start_menu_open) as usize;
        close_start_menu();
    }
    checks.push(("Windows seule, 20 fois : launcher demandé 20 fois", count() == 20, count().to_string()));
    checks.push(("le menu Démarrer ne s'ouvre jamais", opened_start == 0, opened_start.to_string()));
    press(&[VK_RWIN]);
    checks.push(("touche Windows droite", wait(500, || count() == 21), count().to_string()));
    checks.push(("aucune touche laissée enfoncée, vérifié après chaque appui", stuck_after == 0 && !stuck(), stuck_after.to_string()));

    let (before, open) = (count(), run_dialogs());
    press(&[VK_LWIN, VIRTUAL_KEY(b'R' as u16)]);
    let new = || run_dialogs().into_iter().find(|h| !open.contains(h));
    let dialog = wait(3000, || new().is_some());
    checks.push(("Win+R reste celui de Windows", dialog && count() == before, format!("nouvelle boîte Exécuter : {dialog}")));
    if let Some(h) = new() {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        wait(1500, || new().is_none());
    }

    let before = SHORTCUT.load(SeqCst);
    press(&[VK_CONTROL, VK_MENU, VK_SPACE]);
    checks.push(("Ctrl+Alt+Espace marche avec le crochet", wait(500, || SHORTCUT.load(SeqCst) == before + 1), String::new()));

    set(Mode::ShortcutOnly);
    let (before, win) = (SHORTCUT.load(SeqCst), count());
    press(&[VK_CONTROL, VK_MENU, VK_SPACE]);
    checks.push(("… et sans aucun crochet", !HOOKED.load(SeqCst) && wait(500, || SHORTCUT.load(SeqCst) == before + 1), String::new()));
    press(&[VK_LWIN]);
    let native = wait(3000, start_menu_open);
    checks.push(("crochet retiré : Windows retrouve sa touche", native == control && count() == win, format!("{native}")));
    close_start_menu();

    set(Mode::Off);
    let before = (SHORTCUT.load(SeqCst), count());
    press(&[VK_CONTROL, VK_MENU, VK_SPACE]);
    std::thread::sleep(Duration::from_millis(200));
    checks.push(("mode « off » : Azuria n'écoute plus rien", (SHORTCUT.load(SeqCst), count()) == before, String::new()));

    // Coût : 4 000 événements d'une touche sans effet.
    set(Mode::Full);
    CALLS.lock().unwrap().clear();
    for _ in 0..2000 {
        unsafe { SendInput(&[key(VK_F24, false, 0), key(VK_F24, true, 0)], size_of::<INPUT>() as i32) };
    }
    wait(3000, || CALLS.lock().unwrap().len() >= 4000);
    // Et le chemin le plus long, celui qui ouvre le launcher.
    for _ in 0..50 {
        press(&[VK_LWIN]);
    }
    std::thread::sleep(Duration::from_millis(50));
    let mut calls = CALLS.lock().unwrap().clone();
    calls.sort();
    let q = |p: f64| calls.get(((calls.len().max(1) - 1) as f64 * p) as usize).map_or(f64::MAX, |v| *v as f64 / 1000.0);
    checks.push(("durée dans le crochet (hors chaîne suivante), ouvertures comprises : max < 5 ms", q(1.0) < 5000.0 && calls.len() >= 4000, format!("n={} p50={:.1} µs p99={:.1} µs max={:.1} µs", calls.len(), q(0.5), q(0.99), q(1.0))));

    // Réversible : après la sortie du fil, plus rien n'est installé.
    let win = count();
    drop(keys);
    press(&[VK_LWIN]);
    let native = wait(3000, start_menu_open);
    checks.push(("à la sortie, Windows retrouve sa touche", native == control && count() == win, format!("{native}")));
    close_start_menu();

    // Les vraies règles, avec un vrai processus : un « jeu protégé » démarre en arrière-plan, sans changer le premier plan.
    let game = std::env::temp_dir().join("azuria-jeu-protege.exe");
    std::fs::copy(std::env::current_exe().unwrap(), &game).unwrap();
    let rules = r#"{"default":"full","fullscreen":"shortcut_only","games":[{"exe":"azuria-jeu-protege.exe","mode":"off","while_running":true}]}"#;
    EVALUATIONS.lock().unwrap().reserve(100);
    let watcher = Watcher::start(Policy::parse(rules).unwrap(), |_, _| {});
    let hooked = wait(2000, || HOOKED.load(SeqCst));
    let front = unsafe { GetForegroundWindow() };
    let t = Instant::now();
    let mut child = std::process::Command::new(&game).arg("--sleep").spawn().unwrap();
    let removed = wait(5000, || !HOOKED.load(SeqCst));
    let delay = t.elapsed().as_millis();
    let same = unsafe { GetForegroundWindow() } == front;
    checks.push(("jeu protégé lancé en arrière-plan : crochet retiré en moins de 1,5 s", hooked && removed && same && delay < 1500, format!("{delay} ms, premier plan inchangé : {same}")));
    let quiet = (count(), SHORTCUT.load(SeqCst));
    for _ in 0..8 {
        press(&[VK_CONTROL, VK_MENU, VK_SPACE]); // pendant plus de 2 s, donc à travers plusieurs évaluations
        std::thread::sleep(Duration::from_millis(250));
    }
    checks.push(("… et Azuria n'écoute plus rien tant qu'il tourne", (count(), SHORTCUT.load(SeqCst)) == quiet, String::new()));
    let _ = child.kill();
    let _ = child.wait();
    checks.push(("jeu fermé : le crochet revient", wait(3000, || HOOKED.load(SeqCst)), String::new()));
    let mut late = 0;
    for _ in 0..5 {
        let mut c = std::process::Command::new(&game).arg("--sleep").spawn().unwrap();
        late += !wait(1500, || !HOOKED.load(SeqCst)) as usize;
        let _ = c.kill();
        let _ = c.wait();
        late += !wait(1500, || HOOKED.load(SeqCst)) as usize;
    }
    checks.push(("cinq lancements et fermetures de suite : toujours suivis", late == 0, late.to_string()));
    press(&[VK_LWIN]);
    checks.push(("après ces reprises, Windows seule marche encore", wait(500, || count() == quiet.0 + 1), count().to_string()));
    std::thread::sleep(Duration::from_secs(4));
    drop(watcher);
    checks.push(("surveillance arrêtée : plus de crochet", !HOOKED.load(SeqCst), String::new()));
    let _ = std::fs::remove_file(&game);
    let mut eval = EVALUATIONS.lock().unwrap().clone();
    eval.sort();
    let median = eval.get(eval.len() / 2).copied().unwrap_or(u32::MAX) as f64 / 1000.0;
    checks.push(("durée d'une évaluation des règles : moins de 10 ms", median < 10.0, format!("{} évaluations, médiane {median:.1} ms de temps écoulé (borne haute du CPU), au moins une par seconde", eval.len())));

    let ok = checks.iter().all(|c| c.1);
    let lines: Vec<String> = checks.iter().map(|(n, ok, d)| format!("{{\"name\":{n:?},\"ok\":{ok},\"detail\":{d:?}}}")).collect();
    println!("{{\"ok\":{ok},\"checks\":[\n{}\n]}}", lines.join(",\n"));
    ok
}

fn main() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--watch") => watch(args.get(2)),
        Some("--sleep") => std::thread::sleep(Duration::from_secs(60)),
        Some("--auto") => std::process::exit(if auto() { 0 } else { 1 }),
        _ => eprintln!("winkey --watch [regles.json] | --auto"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_finished_list_counts() {
        assert!(complete(Err(ERROR_NO_MORE_FILES.to_hresult().into())));
        assert!(!complete(Err(ERROR_ACCESS_DENIED.to_hresult().into())));
        assert!(!complete(Err(ERROR_BAD_LENGTH.to_hresult().into())));
        assert!(!complete(Ok(())));
    }

    #[test]
    fn the_real_list_contains_this_process() {
        let list = processes().expect("liste complète");
        assert!(name_of(&list, std::process::id()).is_some());
    }
}
