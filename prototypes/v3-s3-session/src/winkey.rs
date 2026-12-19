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
const WM_APPLY: u32 = WM_APP + 1; // wParam = mode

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
        // SAFETY : pour HC_ACTION, lParam pointe sur un KBDLLHOOKSTRUCT valide pendant l'appel.
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let verdict = KEY.with(|s| s.borrow_mut().on_key(k.vkCode as u16, down, k.dwExtraInfo == OURS));
        if let Verdict::OpenLauncher { key: vk } = verdict {
            let release = [key(MASK, false, OURS), key(MASK, true, OURS), key(VIRTUAL_KEY(vk), true, OURS)];
            // Si l'envoi échoue, on laisse passer le vrai relâchement : la touche ne reste jamais enfoncée.
            if unsafe { SendInput(&release, size_of::<INPUT>() as i32) } == release.len() as u32 {
                LAUNCHER.fetch_add(1, SeqCst);
                record(start);
                return LRESULT(1);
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
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Keys {
    fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        let thread = std::thread::spawn(move || unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE); // crée la file
            let _ = tx.send(GetCurrentThreadId());
            let mut hook: Option<HHOOK> = None;
            let mut shortcut = false;
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_HOTKEY {
                    SHORTCUT.fetch_add(1, SeqCst);
                }
                if msg.message != WM_APPLY {
                    continue;
                }
                let (want_hook, want_shortcut) = (msg.wParam.0 == Mode::Full as usize, msg.wParam.0 != Mode::Off as usize);
                // Toujours réinstaller : Windows retire en silence un crochet jugé trop lent, sans prévenir.
                if let Some(h) = hook.take() {
                    let _ = UnhookWindowsHookEx(h);
                }
                KEY.with(|k| k.borrow_mut().reset());
                if want_hook {
                    hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(GetModuleHandleW(None).unwrap_or_default().into()), 0).ok();
                }
                HOOKED.store(hook.is_some(), SeqCst);
                if want_shortcut != shortcut {
                    shortcut = if want_shortcut {
                        RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32).is_ok()
                    } else {
                        let _ = UnregisterHotKey(None, 1);
                        false
                    };
                }
            }
            if let Some(h) = hook {
                let _ = UnhookWindowsHookEx(h);
            }
            let _ = UnregisterHotKey(None, 1);
        });
        Self { thread_id: rx.recv().expect("fil des touches"), thread: Some(thread) }
    }

    fn apply(&self, mode: Mode) {
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_APPLY, WPARAM(mode as usize), LPARAM(0)) };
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

fn exe_of(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize]).rsplit('\\').next().unwrap_or_default().to_string()
    }
}

fn foreground() -> (String, bool) {
    unsafe {
        let h = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let (mut r, mut mi) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        let _ = GetWindowRect(h, &mut r);
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
        let mut class = [0u16; 32];
        let n = GetClassNameW(h, &mut class) as usize;
        let desktop = matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW");
        (exe_of(pid), r == mi.rcMonitor && !desktop && !h.is_invalid())
    }
}

/// Noms des processus : la liste publique du système, sans ouvrir aucun processus (ni jeu, ni anti-triche).
fn running() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut next = Process32FirstW(s, &mut e);
        while next.is_ok() {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            out.push(String::from_utf16_lossy(&e.szExeFile[..n]));
            next = Process32NextW(s, &mut e);
        }
        let _ = CloseHandle(s);
    }
    out
}

fn mode_now(policy: &Policy) -> (Mode, String) {
    let (exe, fullscreen) = foreground();
    (policy.decide(&Context { foreground: &exe, fullscreen, running: &running() }), exe)
}

static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    let _ = unsafe { PostThreadMessageW(MAIN_THREAD.load(SeqCst), WM_APP, WPARAM(0), LPARAM(0)) };
}

fn watch(path: Option<&String>) {
    let text = path.map(|p| std::fs::read_to_string(p).expect("règles")).unwrap_or_else(|| include_str!("../regles-touches.json").into());
    let policy = Policy::parse(&text).unwrap_or_else(|e| panic!("{e}"));
    let keys = Keys::start();
    unsafe {
        MAIN_THREAD.store(GetCurrentThreadId(), SeqCst);
        let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        let mut msg = MSG::default();
        let _ = PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(0), LPARAM(0));
        SetTimer(None, 0, 250, None); // affichage seulement
        let mut seen = (0, 0);
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.message == WM_APP {
                let (mode, exe) = mode_now(&policy);
                keys.apply(mode);
                println!("premier plan : {exe} -> {mode:?}");
            }
            let now = (LAUNCHER.load(SeqCst), SHORTCUT.load(SeqCst));
            if now != seen {
                println!("launcher demandé (touche Windows : {}, Ctrl+Alt+Espace : {})", now.0, now.1);
                seen = now;
            }
            DispatchMessageW(&msg);
        }
        let _ = UnhookWinEvent(hook);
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
    let exe = foreground().0.to_lowercase();
    exe.starts_with("startmenuexperiencehost") || exe.starts_with("searchhost") || exe.starts_with("searchapp")
}

fn close_start_menu() {
    if start_menu_open() {
        press(&[VK_ESCAPE]);
        wait(1500, || !start_menu_open());
    }
}

fn run_dialog() -> Option<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let mut class = [0u16; 16];
        let n = unsafe { GetClassNameW(h, &mut class) } as usize;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if String::from_utf16_lossy(&class[..n]) == "#32770" && unsafe { IsWindowVisible(h) }.as_bool() && exe_of(pid).eq_ignore_ascii_case("explorer.exe") {
            unsafe { *(l.0 as *mut Option<HWND>) = Some(h) };
            return false.into();
        }
        true.into()
    }
    let mut found = None;
    let _ = unsafe { EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize)) };
    found
}

fn auto() -> bool {
    let mut checks: Vec<(&str, bool, String)> = Vec::new();
    CALLS.lock().unwrap().reserve(20_000);
    let keys = Keys::start();
    let set = |mode: Mode| {
        keys.apply(mode);
        wait(1000, || HOOKED.load(SeqCst) == (mode == Mode::Full));
        std::thread::sleep(Duration::from_millis(60));
    };
    let count = || LAUNCHER.load(SeqCst);

    // Témoin : sans crochet, la touche Windows ouvre bien le menu Démarrer. Sinon, la suite ne prouverait rien.
    set(Mode::Off);
    press(&[VK_LWIN]);
    let control = wait(3000, start_menu_open);
    checks.push(("témoin : sans crochet, le menu Démarrer s'ouvre", control, foreground().0));
    close_start_menu();

    set(Mode::Full);
    let mut opened_start = 0;
    for _ in 0..20 {
        press(&[VK_LWIN]);
        opened_start += wait(250, start_menu_open) as usize;
        close_start_menu();
    }
    checks.push(("Windows seule, 20 fois : launcher demandé 20 fois", count() == 20, count().to_string()));
    checks.push(("le menu Démarrer ne s'ouvre jamais", opened_start == 0, opened_start.to_string()));
    press(&[VK_RWIN]);
    checks.push(("touche Windows droite", wait(500, || count() == 21), count().to_string()));
    let stuck = unsafe { GetAsyncKeyState(VK_LWIN.0 as i32) | GetAsyncKeyState(VK_RWIN.0 as i32) } < 0;
    checks.push(("la touche n'est jamais laissée enfoncée", !stuck, stuck.to_string()));

    let before = count();
    press(&[VK_LWIN, VIRTUAL_KEY(b'R' as u16)]);
    let dialog = wait(3000, || run_dialog().is_some());
    checks.push(("Win+R reste celui de Windows", dialog && count() == before, format!("boîte Exécuter : {dialog}")));
    if let Some(h) = run_dialog() {
        let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        wait(1500, || run_dialog().is_none());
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
    let mut calls = CALLS.lock().unwrap().clone();
    calls.sort();
    let q = |p: f64| calls.get(((calls.len().max(1) - 1) as f64 * p) as usize).map_or(f64::MAX, |v| *v as f64 / 1000.0);
    checks.push(("coût du crochet par touche : p99 < 1 ms", q(0.99) < 1000.0 && calls.len() >= 4000, format!("n={} p50={:.1} µs p99={:.1} µs max={:.1} µs", calls.len(), q(0.5), q(0.99), q(1.0))));

    // Réversible : après la sortie du fil, plus rien n'est installé.
    let win = count();
    drop(keys);
    press(&[VK_LWIN]);
    let native = wait(3000, start_menu_open);
    checks.push(("à la sortie, Windows retrouve sa touche", native == control && count() == win, format!("{native}")));
    close_start_menu();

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
        Some("--auto") => std::process::exit(if auto() { 0 } else { 1 }),
        _ => eprintln!("winkey --watch [regles.json] | --auto"),
    }
}
