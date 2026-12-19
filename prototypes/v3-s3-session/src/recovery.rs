//! S3, suite : la session se répare-t-elle toujours ? Rien de persistant n'est modifié ; les barres sont seulement
//! masquées (`SW_HIDE`), puis rendues dans leur état **d'avant** Azuria.
//!
//! Trois protections, de la plus rapide à la plus lente :
//!   1. Azuria rend les barres en sortant (sortie normale, fin de session Windows) ;
//!   2. un gardien, processus séparé, les rend si Azuria meurt, et tient le raccourci de secours si Azuria se bloque.
//!      Azuria ne masque rien tant que le gardien n'a pas confirmé qu'il est prêt, raccourci compris ;
//!   3. l'état d'avant est sur le disque, avec son propriétaire : si les deux meurent ensemble, le prochain lancement ou
//!      `--restore` répare. Il n'y a pas de réparation automatique dans ce cas.
//!
//!   recovery.exe --auto [cycles]        banc, JSON en sortie ; `--explorer` ajoute le redémarrage de l'Explorateur
//!   recovery.exe --restore              secours manuel
//! Modes internes : --shell, --guard <handle Azuria> <handle événement> <propriétaire>.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const CLASS: PCWSTR = w!("AzuriaS3Shell");
const GUARD_CLASS: PCWSTR = w!("AzuriaS3Guard");
const WM_HANG: u32 = WM_APP + 1;
const RESCUE: i32 = 1;
const ALREADY_RUNNING: i32 = 5;
const NO_GUARD: i32 = 6;

fn taskbars() -> Vec<HWND> {
    let mut v = Vec::new();
    unsafe {
        if let Ok(h) = FindWindowW(w!("Shell_TrayWnd"), None) {
            v.push(h);
        }
        let mut after = None;
        while let Ok(h) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), None) {
            v.push(h);
            after = Some(h);
        }
    }
    v
}

/// Identité d'une barre qui survit à un redémarrage de l'Explorateur : sa classe et son écran, jamais son HWND, que
/// Windows peut redonner à une autre fenêtre.
fn key(h: HWND) -> String {
    let mut class = [0u16; 64];
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        let n = GetClassNameW(h, &mut class) as usize;
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi as *mut _ as *mut MONITORINFO);
        let end = mi.szDevice.iter().position(|c| *c == 0).unwrap_or(0);
        format!("{}|{}", String::from_utf16_lossy(&class[..n]), String::from_utf16_lossy(&mi.szDevice[..end]))
    }
}

fn is_visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) }.as_bool()
}
fn states() -> Vec<bool> {
    taskbars().into_iter().map(is_visible).collect()
}
fn show(h: HWND, visible: bool) {
    let _ = unsafe { ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE }) };
}
fn hide_all() {
    taskbars().into_iter().filter(|h| is_visible(*h)).for_each(|h| show(h, false));
}

// --- État d'avant, sur le disque --------------------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Saved {
    Nothing,
    Corrupt,
    Session { owner: String, hidden: Vec<String> },
}

#[derive(Debug, PartialEq)]
enum Restored {
    Done,
    /// L'état appartient à une autre session d'Azuria : ce n'est pas à nous d'y toucher.
    NotMine,
    /// Pas de barre à rendre (l'Explorateur est absent), ou résultat non vérifié : l'état est gardé, il faut réessayer.
    NotYet,
}

/// Un fichier par session Windows : deux sessions du même utilisateur partagent le dossier temporaire.
fn state_file() -> PathBuf {
    let mut session = 0;
    let _ = unsafe { windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut session) };
    std::env::temp_dir().join(format!("azuria-s3-etat-{session}.txt"))
}

/// Un seul processus à la fois lit, rend et efface l'état. `None` : verrou pas obtenu, rien n'a été fait.
fn locked<T>(f: impl FnOnce() -> T) -> Option<T> {
    unsafe {
        let m = CreateMutexW(None, false, w!("Local\\AzuriaS3State")).ok()?;
        // Un verrou abandonné par un processus tué est acquis quand même.
        let out = matches!(WaitForSingleObject(m, 3000), WAIT_OBJECT_0 | WAIT_ABANDONED).then(|| {
            let out = f();
            let _ = ReleaseMutex(m);
            out
        });
        let _ = CloseHandle(m);
        out
    }
}

fn read_state() -> Saved {
    let Ok(text) = std::fs::read_to_string(state_file()) else {
        return if state_file().exists() { Saved::Corrupt } else { Saved::Nothing };
    };
    let mut lines = text.lines();
    match (lines.next().and_then(|l| l.strip_prefix("owner=")), text.ends_with("fin\n")) {
        (Some(owner), true) => {
            let hidden = lines.filter_map(|l| l.strip_prefix("hidden=").map(String::from)).collect();
            Saved::Session { owner: owner.into(), hidden }
        }
        _ => Saved::Corrupt,
    }
}

/// Rend les barres. Un état illisible compte comme « tout était visible » : le choix sûr. L'état n'est effacé qu'une fois
/// le résultat vérifié.
fn restore(owner: Option<&str>) -> Restored {
    locked(|| {
        let saved = read_state();
        let hidden = match &saved {
            Saved::Session { owner: o, .. } if owner.is_some_and(|mine| mine != o) => return Restored::NotMine,
            Saved::Nothing if owner.is_some() => return Restored::NotMine, // déjà rendu
            Saved::Session { hidden, .. } => hidden.clone(),
            _ => Vec::new(),
        };
        let bars = taskbars();
        if bars.is_empty() {
            return Restored::NotYet;
        }
        bars.iter().for_each(|h| show(*h, !hidden.contains(&key(*h))));
        if bars.iter().any(|h| is_visible(*h) == hidden.contains(&key(*h))) {
            return Restored::NotYet;
        }
        let _ = std::fs::remove_file(state_file());
        Restored::Done
    })
    .unwrap_or(Restored::NotYet)
}

/// Commence une session : répare d'abord celle d'avant si elle a mal fini, puis écrit l'état actuel à notre nom.
fn begin(owner: &str) -> std::io::Result<()> {
    // Réparation impossible : ne surtout pas écrire par-dessus l'état d'origine, on l'aurait perdu.
    if read_state() != Saved::Nothing && restore(None) != Restored::Done {
        return Err(std::io::Error::other("session précédente non réparée"));
    }
    locked(|| {
        let mut text = format!("owner={owner}\n");
        taskbars().into_iter().filter(|h| !is_visible(*h)).for_each(|h| text += &format!("hidden={}\n", key(h)));
        text += "fin\n";
        let tmp = state_file().with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, state_file()) // atomique : jamais un fichier à moitié écrit
    })
    .unwrap_or_else(|| Err(std::io::Error::other("verrou occupé")))
}

/// PID et date de création : unique, même si Windows redonne le PID.
fn my_id() -> String {
    let (mut c, mut e, mut k, mut u) = Default::default();
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    format!("{}-{:x}{:08x}", std::process::id(), c.dwHighDateTime, c.dwLowDateTime)
}

// --- « Azuria » ---------------------------------------------------------------------------------------------------------

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static STOPPING: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn shell_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // L'Explorateur vient de redémarrer : ses barres sont neuves, et visibles.
        _ if m != 0 && m == TASKBAR_CREATED.load(SeqCst) && !STOPPING.load(SeqCst) => hide_all(),
        WM_QUERYENDSESSION => return LRESULT(1),
        WM_ENDSESSION if w.0 != 0 => {
            STOPPING.store(true, SeqCst); // d'abord : plus rien ne doit masquer à nouveau
            restore(Some(&my_id()));
        }
        WM_CLOSE => unsafe { PostQuitMessage(0) },
        WM_HANG => std::thread::sleep(Duration::from_secs(60)),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn on_show(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && !STOPPING.load(SeqCst) && taskbars().contains(&h) {
        show(h, false); // remplace le sondage à 100 ms du premier spike
    }
}

fn window(class: PCWSTR, proc_: WNDPROC) -> Result<HWND> {
    unsafe {
        let inst = GetModuleHandleW(None)?;
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: proc_, hInstance: inst.into(), lpszClassName: class, ..Default::default() });
        // Fenêtre de premier niveau, jamais montrée : une fenêtre « message seulement » ne recevrait pas TaskbarCreated.
        CreateWindowExW(WS_EX_TOOLWINDOW, class, class, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)
    }
}

/// Lance un gardien et attend sa confirmation. Il reçoit un handle hérité d'Azuria, pas un PID que Windows pourrait
/// redonner à un autre processus, avec les seuls droits d'attendre et d'arrêter.
fn spawn_guard(owner: &str) -> Option<Child> {
    unsafe {
        let me = GetCurrentProcess();
        let mut azuria = HANDLE::default();
        DuplicateHandle(me, me, me, &mut azuria, (PROCESS_SYNCHRONIZE | PROCESS_TERMINATE).0, true, DUPLICATE_HANDLE_OPTIONS(0)).ok()?;
        let inherit = windows::Win32::Security::SECURITY_ATTRIBUTES { nLength: size_of::<windows::Win32::Security::SECURITY_ATTRIBUTES>() as u32, bInheritHandle: true.into(), ..Default::default() };
        let ready = CreateEventW(Some(&inherit), true, false, None).ok()?;
        let child = Command::new(std::env::current_exe().ok()?)
            .args(["--guard", &(azuria.0 as isize).to_string(), &(ready.0 as isize).to_string(), owner])
            .stdout(Stdio::null())
            .spawn();
        let confirmed = child.is_ok() && WaitForSingleObject(ready, 3000) == WAIT_OBJECT_0;
        let _ = CloseHandle(ready);
        let _ = CloseHandle(azuria);
        match child {
            Ok(c) if confirmed => Some(c),
            Ok(mut c) => {
                let _ = c.kill();
                None
            }
            Err(_) => None,
        }
    }
}

fn shell() -> i32 {
    unsafe {
        // Une seule Azuria par session Windows. Le verrou d'une Azuria tuée est abandonné, donc repris.
        let Ok(instance) = CreateMutexW(None, false, w!("Local\\AzuriaS3Instance")) else { return ALREADY_RUNNING };
        if WaitForSingleObject(instance, 0) == WAIT_TIMEOUT {
            return ALREADY_RUNNING;
        }
    }
    let id = my_id();
    if begin(&id).is_err() {
        return NO_GUARD; // pas d'état d'avant sûr : on ne masque rien
    }
    let Some(mut guard) = spawn_guard(&id) else {
        restore(Some(&id));
        return NO_GUARD; // pas de gardien prêt : on ne masque rien
    };
    unsafe {
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), SeqCst);
        if window(CLASS, Some(shell_proc)).is_err() {
            restore(Some(&id));
            return NO_GUARD;
        }
        let hook = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(on_show), 0, 0, WINEVENT_OUTOFCONTEXT);
        hide_all();
        let mut msg = MSG::default();
        'run: loop {
            let handle = HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&guard));
            // Dort jusqu'à un message, ou la mort du gardien : aucun réveil périodique.
            if MsgWaitForMultipleObjects(Some(&[handle]), false, INFINITE, QS_ALLINPUT) == WAIT_OBJECT_0 {
                let _ = guard.wait();
                match spawn_guard(&id) {
                    Some(g) => guard = g,
                    None => break 'run, // plus de protection possible : on rend la main à Windows
                }
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'run;
                }
                DispatchMessageW(&msg);
            }
        }
        STOPPING.store(true, SeqCst);
        let _ = UnhookWinEvent(hook);
    }
    restore(Some(&id));
    0
}

// --- Gardien -------------------------------------------------------------------------------------------------------------

static WATCHED: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn guard_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_HOTKEY && w.0 as i32 == RESCUE {
        // Azuria ne répond plus : on l'arrête. La suite est la même qu'après un crash.
        let _ = unsafe { TerminateProcess(HANDLE(WATCHED.load(SeqCst) as _), 3) };
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn guard(azuria: isize, ready: isize, owner: &str) -> Result<()> {
    unsafe {
        let azuria = HANDLE(azuria as _);
        WATCHED.store(azuria.0 as isize, SeqCst);
        let hwnd = window(GUARD_CLASS, Some(guard_proc))?;
        // Ctrl+Alt+Maj+Retour arrière (F12 est réservée aux débogueurs). Sans lui, pas de confirmation : Azuria ne masque
        // rien. Un gardien remplacé peut mettre un instant à libérer le raccourci.
        let start = Instant::now();
        while let Err(e) = RegisterHotKey(Some(hwnd), RESCUE, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_BACK.0 as u32) {
            if start.elapsed() > Duration::from_secs(2) {
                return Err(e);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        SetEvent(HANDLE(ready as _))?;
        let _ = CloseHandle(HANDLE(ready as _));
        let mut msg = MSG::default();
        while MsgWaitForMultipleObjects(Some(&[azuria]), false, INFINITE, QS_ALLINPUT) != WAIT_OBJECT_0 {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
    // Sortie normale : l'état est déjà rendu, ou appartient déjà à une nouvelle Azuria. Explorateur absent : on attend.
    let start = Instant::now();
    while restore(Some(owner)) == Restored::NotYet && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// Secours manuel. Session active : on lui demande de se fermer, elle rend tout elle-même. Toucher à son état dans son dos
/// lui ferait perdre la trace de l'original. Bloquée : seul le raccourci de secours peut l'arrêter.
fn rescue_command() -> i32 {
    let alive = || unsafe {
        CreateMutexW(None, false, w!("Local\\AzuriaS3Instance")).is_ok_and(|m| {
            let busy = WaitForSingleObject(m, 0) == WAIT_TIMEOUT;
            if !busy {
                let _ = ReleaseMutex(m);
            }
            let _ = CloseHandle(m);
            busy
        })
    };
    if alive() {
        post(CLASS, WM_CLOSE, 0);
        if wait(3000, || !alive()).is_none() {
            eprintln!("Azuria ne répond pas : Ctrl+Alt+Maj+Retour arrière l'arrête et rend les barres.");
            return ALREADY_RUNNING;
        }
        return (read_state() != Saved::Nothing) as i32;
    }
    (restore(None) != Restored::Done) as i32
}

// --- Banc -----------------------------------------------------------------------------------------------------------------

fn wait(ms: u64, cond: impl Fn() -> bool) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        if cond() {
            return Some(t.elapsed().as_secs_f64() * 1000.0);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}

fn hidden() -> bool {
    !taskbars().is_empty() && states().iter().all(|v| !v)
}
fn find(class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowW(class, None) }.ok()
}
fn pid_of(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}
/// Handle ouvert d'avance, pour tuer deux processus à quelques microsecondes d'écart.
fn killer(pid: u32) -> impl FnOnce() {
    let p = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) };
    move || {
        if let Ok(p) = p {
            unsafe {
                let _ = TerminateProcess(p, 9);
                let _ = CloseHandle(p);
            }
        }
    }
}
fn spawn_shell() -> Child {
    Command::new(std::env::current_exe().unwrap()).arg("--shell").stdout(Stdio::null()).spawn().unwrap()
}
fn start() -> Child {
    let c = spawn_shell();
    assert!(wait(6000, || hidden() && find(CLASS).is_some_and(|h| pid_of(h) == c.id())).is_some(), "Azuria ne démarre pas");
    c
}
fn post(class: PCWSTR, m: u32, w: usize) {
    if let Some(h) = find(class) {
        let _ = unsafe { PostMessageW(Some(h), m, WPARAM(w), LPARAM(0)) };
    }
}
/// Le raccourci de secours, tapé pour de vrai.
fn press_rescue() {
    let keys = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_BACK];
    let input = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
    };
    let all: Vec<INPUT> = keys.iter().map(|k| input(*k, false)).chain(keys.iter().rev().map(|k| input(*k, true))).collect();
    for i in all {
        unsafe { SendInput(&[i], size_of::<INPUT>() as i32) };
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn auto(cycles: usize, explorer: bool) -> bool {
    let mut checks: Vec<(String, bool, String)> = Vec::new();
    let mut check = |n: &str, ok: bool, d: String| {
        eprintln!("{} {n} | {d}", if ok { "ok" } else { "KO" });
        checks.push((n.into(), ok, d));
    };
    check("aucune session Azuria au départ", read_state() == Saved::Nothing && find(CLASS).is_none(), format!("{:?}", read_state()));
    let before = states();
    let back = |ms| wait(ms, || states() == before && read_state() == Saved::Nothing);
    let ended = || wait(4000, || find(GUARD_CLASS).is_none() && find(CLASS).is_none()).is_some();
    check("des barres visibles au départ", before.contains(&true), format!("{before:?}"));

    let (mut normal, mut crash) = (Vec::new(), Vec::new());
    for i in 0..cycles {
        let mut c = start();
        if i % 2 == 0 {
            post(CLASS, WM_CLOSE, 0);
            normal.extend(back(3000));
        } else {
            let _ = c.kill();
            crash.extend(back(3000));
        }
        let _ = c.wait();
        ended();
    }
    let stats = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let at = |p: f64| v.get(((v.len().max(1) - 1) as f64 * p) as usize).copied().unwrap_or(f64::NAN);
        format!("{} fois, médiane {:.0} ms, max {:.0} ms", v.len(), at(0.5), at(1.0))
    };
    check("sorties normales : état d'avant rendu", normal.len() == cycles.div_ceil(2), stats(&mut normal));
    check("Azuria tué : le gardien rend l'état d'avant", crash.len() == cycles / 2, stats(&mut crash));

    let mut c = start();
    let mut second = spawn_shell();
    let code = second.wait().ok().and_then(|s| s.code());
    check("seconde Azuria : refusée, sans rien toucher", code == Some(ALREADY_RUNNING) && hidden() && read_state() != Saved::Nothing, format!("{code:?}"));

    let first = find(GUARD_CLASS).map(pid_of);
    killer(first.unwrap_or(0))();
    let again = wait(5000, || find(GUARD_CLASS).map(pid_of).is_some_and(|p| Some(p) != first));
    check("gardien tué : Azuria en relance un, barres toujours masquées", again.is_some() && hidden(), format!("{again:?} ms"));
    std::thread::sleep(Duration::from_millis(300));
    let _ = c.kill();
    check("… et le nouveau gardien protège bien", back(3000).is_some(), String::new());
    let _ = c.wait();
    ended();

    // Crash suivi d'un relancement immédiat : l'ancien gardien et la nouvelle Azuria se croisent.
    let mut crossed = 0;
    for _ in 0..20 {
        let mut c = start();
        let _ = c.kill();
        let _ = c.wait();
        let mut d = start();
        std::thread::sleep(Duration::from_millis(60)); // l'ancien gardien a fini
        crossed += (hidden() && matches!(read_state(), Saved::Session { .. })) as usize;
        post(CLASS, WM_CLOSE, 0);
        back(3000);
        let _ = d.wait();
        ended();
    }
    check("crash puis relancement immédiat, 20 fois : l'ancien gardien ne défait pas la nouvelle session", crossed == 20, crossed.to_string());

    let mut stranded = false;
    for _ in 0..10 {
        let mut c = start();
        let (a, b) = (killer(find(GUARD_CLASS).map_or(0, pid_of)), killer(c.id()));
        a();
        b();
        let _ = c.wait();
        std::thread::sleep(Duration::from_millis(400));
        stranded = hidden() && find(GUARD_CLASS).is_none();
        if stranded {
            break;
        }
        ended();
        restore(None);
    }
    check("les deux tués ensemble : les barres restent masquées (limite assumée)", stranded, String::new());
    let mut c = start(); // répare d'abord : l'état d'avant vient du fichier, pas des barres masquées
    post(CLASS, WM_CLOSE, 0);
    check("… et le lancement suivant répare", back(3000).is_some(), String::new());
    let _ = c.wait();
    ended();

    let mut c = start();
    post(CLASS, WM_HANG, 0);
    let answers = || find(CLASS).is_some_and(|h| unsafe { SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 100, None) }.0 != 0);
    let hung = wait(3000, || !answers()).is_some(); // vraiment bloquée avant d'appuyer
    press_rescue();
    let rescued = back(3000);
    check("Azuria bloqué : le raccourci de secours, tapé au clavier, rend la main", hung && rescued.is_some(), format!("{rescued:?} ms"));
    let _ = c.kill();
    let _ = c.wait();
    ended();

    // Secours manuel pendant une session active : elle se ferme proprement, l'état d'origine n'est pas perdu.
    let mut c = start();
    let code = Command::new(std::env::current_exe().unwrap()).arg("--restore").stdout(Stdio::null()).status().ok().and_then(|s| s.code());
    let closed = c.wait().ok().and_then(|s| s.code());
    check("« --restore » pendant une session : elle se ferme et rend tout", code == Some(0) && closed == Some(0) && back(2000).is_some(), format!("{code:?}, {closed:?}"));
    ended();

    // Raccourci de secours déjà pris par un autre logiciel : pas de gardien prêt, donc rien n'est masqué.
    unsafe {
        let taken = RegisterHotKey(None, 99, MOD_CONTROL | MOD_ALT | MOD_SHIFT, VK_BACK.0 as u32).is_ok();
        let code = spawn_shell().wait().ok().and_then(|s| s.code());
        let _ = UnregisterHotKey(None, 99);
        check("raccourci de secours indisponible : Azuria refuse de masquer", taken && code == Some(NO_GUARD) && states() == before && read_state() == Saved::Nothing, format!("{code:?}"));
    }
    ended();

    // Verrou tenu par un autre processus : Azuria renonce au lieu de toucher à l'état sans protection.
    unsafe {
        let m = CreateMutexW(None, true, w!("Local\\AzuriaS3State")).expect("verrou");
        let code = spawn_shell().wait().ok().and_then(|s| s.code());
        let _ = ReleaseMutex(m);
        let _ = CloseHandle(m);
        check("verrou d'état occupé : Azuria refuse de masquer", code == Some(NO_GUARD) && states() == before && read_state() == Saved::Nothing, format!("{code:?}"));
    }
    ended();

    let mut c = start();
    if let Some(h) = find(CLASS) {
        unsafe { SendMessageTimeoutW(h, WM_ENDSESSION, WPARAM(1), LPARAM(0), SMTO_ABORTIFHUNG, 2000, None) };
    }
    std::thread::sleep(Duration::from_millis(300)); // les événements d'affichage ont eu le temps d'arriver
    check("fin de session Windows (message simulé) : barres rendues, et pas masquées à nouveau", states() == before, String::new());
    let _ = c.kill();
    let _ = c.wait();
    ended();

    // Une barre que l'utilisateur avait déjà masquée par un autre moyen.
    let bar = *taskbars().last().expect("barre");
    show(bar, false);
    let custom = states();
    let mut c = start();
    let _ = c.kill();
    let _ = c.wait();
    let kept = wait(3000, || read_state() == Saved::Nothing) .is_some() && states() == custom;
    check("une barre déjà masquée avant Azuria le reste après", kept, format!("{custom:?}"));
    ended();
    show(bar, true);

    std::fs::write(state_file(), "owner=abc\nhidden=Shell_Tr").unwrap();
    hide_all();
    check("état illisible : tout redevient visible", restore(None) == Restored::Done && states().iter().all(|v| *v), String::new());

    // Réparation d'avant impossible (verrou pris pendant qu'un état existe) : l'état d'origine n'est pas écrasé.
    std::fs::write(state_file(), "owner=ancienne\nfin\n").unwrap();
    unsafe {
        let m = CreateMutexW(None, true, w!("Local\\AzuriaS3State")).expect("verrou");
        let code = spawn_shell().wait().ok().and_then(|s| s.code());
        let kept = matches!(read_state(), Saved::Session { owner, .. } if owner == "ancienne");
        let _ = ReleaseMutex(m);
        let _ = CloseHandle(m);
        check("réparation impossible : l'état d'origine est gardé", code == Some(NO_GUARD) && kept, format!("{code:?}"));
    }
    restore(None);

    let mut c = start();
    taskbars().iter().for_each(|h| show(*h, true));
    let rehidden = wait(2000, hidden);
    check("barre réaffichée par un tiers : masquée à nouveau, sans sondage", rehidden.is_some(), format!("{rehidden:?} ms"));
    if explorer {
        let old = taskbars();
        killer(pid_of(old[0]))();
        let gone = wait(5000, || taskbars().first() != old.first());
        if wait(8000, || !taskbars().is_empty()).is_none() {
            // Windows ne l'a pas relancé de lui-même. ShellExecute : il n'hérite d'aucun de nos handles.
            unsafe { ShellExecuteW(None, w!("open"), w!("explorer.exe"), None, None, SW_SHOWNORMAL) };
        }
        let hid = wait(40_000, || hidden() && taskbars().first() != old.first());
        std::thread::sleep(Duration::from_secs(3)); // l'Explorateur finit de s'installer
        check("Explorateur redémarré : nouvelles barres masquées", gone.is_some() && hid.is_some() && hidden(), format!("{hid:?} ms"));
    }
    let _ = c.kill();
    let _ = c.wait();
    let visible = wait(5000, || !states().is_empty() && states().iter().all(|v| *v) && read_state() == Saved::Nothing);
    check("… et tout est rendu après un dernier crash", visible.is_some(), format!("{:?}", states()));
    ended();

    let ok = checks.iter().all(|c| c.1);
    let lines: Vec<String> = checks.iter().map(|(n, ok, d)| format!("{{\"name\":{n:?},\"ok\":{ok},\"detail\":{d:?}}}")).collect();
    println!("{{\"ok\":{ok},\"cycles\":{cycles},\"explorer_restarted\":{explorer},\"checks\":[\n{}\n]}}", lines.join(",\n"));
    ok
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let number = |i: usize| arg(i).and_then(|p| p.parse::<isize>().ok()).unwrap_or(0);
    let code = match arg(1) {
        Some("--shell") => shell(),
        Some("--guard") => guard(number(2), number(3), arg(4).unwrap_or_default()).is_err() as i32,
        Some("--restore") => rescue_command(),
        Some("--auto") => {
            let cycles = number(2).max(2) as usize;
            let ok = std::panic::catch_unwind(|| auto(cycles, args.iter().any(|a| a == "--explorer")));
            if !matches!(ok, Ok(true)) {
                restore(None);
            }
            !matches!(ok, Ok(true)) as i32
        }
        _ => {
            eprintln!("recovery --auto [cycles] [--explorer] | --restore");
            2
        }
    };
    std::process::exit(code);
}
