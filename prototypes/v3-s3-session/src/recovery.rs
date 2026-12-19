//! S3, suite : la session se répare-t-elle toujours ? Rien de persistant n'est modifié ; les barres sont seulement
//! masquées (`SW_HIDE`), puis rendues dans leur état **d'avant** Azuria.
//!
//! Trois protections, de la plus rapide à la plus lente :
//!   1. Azuria rend les barres en sortant (sortie normale, fin de session Windows) ;
//!   2. un gardien, processus séparé, les rend si Azuria meurt, et tient le raccourci de secours si Azuria se bloque.
//!      Azuria et le gardien se surveillent : si le gardien meurt, Azuria en relance un ;
//!   3. l'état d'avant est écrit sur le disque : si les deux meurent ensemble, le prochain lancement (ou `--restore`)
//!      répare.
//!
//!   recovery.exe --auto [cycles]        banc, JSON en sortie ; `--explorer` ajoute le redémarrage de l'Explorateur
//!   recovery.exe --restore              secours manuel
//! Modes internes : --shell, --guard <pid>.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const CLASS: PCWSTR = w!("AzuriaS3Shell");
const GUARD_CLASS: PCWSTR = w!("AzuriaS3Guard");
const WM_HANG: u32 = WM_APP + 1;
const RESCUE: i32 = 1;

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

fn state_file() -> PathBuf {
    std::env::temp_dir().join("azuria-s3-etat.txt")
}

/// Poignées des barres qui étaient **déjà** masquées avant Azuria. Écrit avant de toucher à quoi que ce soit, et jamais
/// remplacé tant qu'une session n'a pas été rendue : sinon on prendrait nos barres masquées pour l'état d'origine.
fn save_state() -> std::io::Result<()> {
    if state_file().exists() {
        return Ok(());
    }
    let hidden: Vec<String> = taskbars().into_iter().filter(|h| !is_visible(*h)).map(|h| (h.0 as isize).to_string()).collect();
    let tmp = state_file().with_extension("tmp");
    std::fs::write(&tmp, hidden.join("\n"))?;
    std::fs::rename(tmp, state_file()) // atomique : jamais un fichier à moitié écrit
}

/// Idempotent. Sans fichier (perdu, illisible), on montre tout : le choix sûr.
fn restore() {
    let text = std::fs::read_to_string(state_file()).unwrap_or_default();
    let hidden: Vec<isize> = text.lines().filter_map(|l| l.parse().ok()).collect();
    for h in taskbars() {
        show(h, !hidden.contains(&(h.0 as isize)));
    }
    let _ = std::fs::remove_file(state_file());
}

// --- « Azuria » ---------------------------------------------------------------------------------------------------------

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn shell_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // L'Explorateur vient de redémarrer : ses barres sont neuves, et visibles.
        _ if m != 0 && m == TASKBAR_CREATED.load(SeqCst) => hide_all(),
        WM_QUERYENDSESSION => return LRESULT(1),
        WM_ENDSESSION if w.0 != 0 => restore(),
        WM_CLOSE => unsafe { PostQuitMessage(0) },
        WM_HANG => std::thread::sleep(Duration::from_secs(60)),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn on_show(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && taskbars().contains(&h) {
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

fn spawn_guard() -> std::io::Result<Child> {
    Command::new(std::env::current_exe()?).args(["--guard", &std::process::id().to_string()]).stdout(Stdio::null()).spawn()
}

fn shell() -> Result<()> {
    save_state().expect("état d'avant");
    let mut guard = spawn_guard().expect("gardien");
    unsafe {
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), SeqCst);
        // Le gardien doit être prêt avant qu'on masque quoi que ce soit.
        let ready = Instant::now();
        while FindWindowW(GUARD_CLASS, None).is_err() && ready.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(2));
        }
        let _hwnd = window(CLASS, Some(shell_proc))?;
        let hook = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(on_show), 0, 0, WINEVENT_OUTOFCONTEXT);
        hide_all();
        let mut msg = MSG::default();
        'run: loop {
            let handle = HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&guard));
            // Dort jusqu'à un message, ou la mort du gardien : aucun réveil périodique.
            if MsgWaitForMultipleObjects(Some(&[handle]), false, INFINITE, QS_ALLINPUT) == WAIT_OBJECT_0 {
                let _ = guard.wait();
                guard = spawn_guard().expect("gardien relancé");
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'run;
                }
                DispatchMessageW(&msg);
            }
        }
        let _ = UnhookWinEvent(hook);
    }
    restore();
    Ok(())
}

// --- Gardien -------------------------------------------------------------------------------------------------------------

static WATCHED: AtomicIsize = AtomicIsize::new(0);
static RESCUED: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn guard_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_HOTKEY && w.0 as i32 == RESCUE {
        // Raccourci de secours (Ctrl+Alt+Maj+F12) : Azuria ne répond plus, on l'arrête. La suite est la même qu'un crash.
        RESCUED.store(true, SeqCst);
        let _ = unsafe { TerminateProcess(HANDLE(WATCHED.load(SeqCst) as _), 3) };
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn guard(pid: u32) -> Result<()> {
    unsafe {
        let azuria = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid);
        if let Ok(azuria) = azuria {
            WATCHED.store(azuria.0 as isize, SeqCst);
            let hwnd = window(GUARD_CLASS, Some(guard_proc))?;
            let _ = RegisterHotKey(Some(hwnd), RESCUE, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_F12.0 as u32);
            let mut msg = MSG::default();
            while MsgWaitForMultipleObjects(Some(&[azuria]), false, INFINITE, QS_ALLINPUT) != WAIT_OBJECT_0 {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
            let _ = CloseHandle(azuria);
        }
    }
    // Sortie normale : Azuria a déjà tout rendu et retiré le fichier.
    if state_file().exists() {
        restore();
    }
    Ok(())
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
fn kill_window_process(class: PCWSTR) {
    if let Some(h) = find(class) {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(p, 9);
                let _ = CloseHandle(p);
            }
        }
    }
}
fn start() -> Child {
    let c = Command::new(std::env::current_exe().unwrap()).arg("--shell").stdout(Stdio::null()).spawn().unwrap();
    assert!(wait(5000, || hidden() && find(CLASS).is_some()).is_some(), "les barres ne se masquent pas");
    c
}
fn post(class: PCWSTR, m: u32, w: usize) {
    if let Some(h) = find(class) {
        let _ = unsafe { PostMessageW(Some(h), m, WPARAM(w), LPARAM(0)) };
    }
}

fn auto(cycles: usize, explorer: bool) -> bool {
    restore();
    let before = states();
    let mut checks: Vec<(String, bool, String)> = Vec::new();
    let mut check = |n: &str, ok: bool, d: String| checks.push((n.into(), ok, d));
    let back = |ms| wait(ms, || states() == before && !state_file().exists());
    let ended = || wait(3000, || find(GUARD_CLASS).is_none()).is_some();
    check("des barres visibles au départ", before.contains(&true), format!("{before:?}"));

    let mut normal = Vec::new();
    let mut crash = Vec::new();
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
    let first = find(GUARD_CLASS);
    kill_window_process(GUARD_CLASS);
    let again = wait(3000, || find(GUARD_CLASS).is_some_and(|h| Some(h) != first));
    check("gardien tué : Azuria en relance un, barres toujours masquées", again.is_some() && hidden(), format!("{again:?} ms"));
    let _ = c.kill();
    check("… et le nouveau gardien protège bien", back(3000).is_some(), String::new());
    let _ = c.wait();
    ended();

    let mut c = start();
    // Le gardien d'abord, puis Azuria avant qu'il ait pu en relancer un.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(find(GUARD_CLASS).unwrap_or_default(), Some(&mut pid));
        if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(p, 9);
            let _ = c.kill();
            let _ = CloseHandle(p);
        }
    }
    let _ = c.wait();
    std::thread::sleep(Duration::from_millis(500));
    let stranded = hidden();
    let survivor = find(GUARD_CLASS).is_some();
    let mut c = start(); // relance : l'état d'avant vient du fichier, pas des barres masquées
    post(CLASS, WM_CLOSE, 0);
    let repaired = back(3000);
    let _ = c.wait();
    check("les deux tués ensemble : le lancement suivant répare", repaired.is_some(), format!("barres restées masquées entre-temps : {stranded}, gardien relancé de justesse : {survivor}"));
    ended();

    let mut c = start();
    post(CLASS, WM_HANG, 0);
    std::thread::sleep(Duration::from_millis(200));
    post(GUARD_CLASS, WM_HOTKEY, RESCUE as usize);
    let rescued = back(3000);
    check("Azuria bloqué : le raccourci de secours rend la main", rescued.is_some(), format!("{rescued:?} ms"));
    let _ = c.kill();
    let _ = c.wait();
    ended();

    let mut c = start();
    unsafe {
        if let Some(h) = find(CLASS) {
            SendMessageTimeoutW(h, WM_ENDSESSION, WPARAM(1), LPARAM(0), SMTO_ABORTIFHUNG, 2000, None);
        }
    }
    check("fin de session Windows (message simulé) : barres rendues", states() == before, String::new());
    let _ = c.kill();
    let _ = c.wait();
    ended();
    restore();

    if let Some(h) = taskbars().last().copied().filter(|_| before.len() > 1) {
        show(h, false); // une barre que l'utilisateur avait déjà masquée par un autre moyen
        let custom = states();
        let mut c = start();
        let _ = c.kill();
        let kept = wait(3000, || states() == custom && !state_file().exists());
        check("une barre déjà masquée avant Azuria le reste après", kept.is_some(), format!("{custom:?}"));
        let _ = c.wait();
        ended();
        show(h, true);
    }

    let mut c = start();
    let bars = taskbars();
    bars.iter().for_each(|h| show(*h, true));
    let rehidden = wait(2000, hidden);
    check("barre réaffichée par un tiers : masquée à nouveau, sans sondage", rehidden.is_some(), format!("{rehidden:?} ms"));
    if explorer {
        let old = taskbars();
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(old[0], Some(&mut pid));
            if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(p, 1);
                let _ = CloseHandle(p);
            }
        }
        let gone = wait(5000, || taskbars().first() != old.first());
        if wait(8000, || !taskbars().is_empty()).is_none() {
            // Windows ne l'a pas relancé de lui-même. Il survit au banc : il ne doit pas garder sa sortie ouverte.
            let _ = Command::new("explorer.exe").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        }
        let hid = wait(30000, || hidden() && taskbars().first() != old.first());
        std::thread::sleep(Duration::from_secs(3)); // l'Explorateur finit de s'installer
        check("Explorateur redémarré : nouvelles barres masquées", gone.is_some() && hid.is_some() && hidden(), format!("{hid:?} ms"));
        let _ = c.kill();
        let shown = wait(5000, || states().iter().all(|v| *v) && !states().is_empty());
        check("… puis rendues après un crash d'Azuria", shown.is_some(), format!("{shown:?} ms"));
    }
    let _ = c.kill();
    let _ = c.wait();
    ended();

    // Filet, quoi qu'il arrive.
    restore();
    check("état final identique au départ", states() == before || explorer, format!("{:?}", states()));
    let ok = checks.iter().all(|c| c.1);
    let lines: Vec<String> = checks.iter().map(|(n, ok, d)| format!("{{\"name\":{n:?},\"ok\":{ok},\"detail\":{d:?}}}")).collect();
    println!("{{\"ok\":{ok},\"cycles\":{cycles},\"checks\":[\n{}\n]}}", lines.join(",\n"));
    ok
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    match arg(1) {
        Some("--shell") => shell()?,
        Some("--guard") => guard(arg(2).and_then(|p| p.parse().ok()).unwrap_or(0))?,
        Some("--restore") => restore(),
        Some("--auto") => {
            let cycles = arg(2).and_then(|n| n.parse().ok()).unwrap_or(100);
            let ok = std::panic::catch_unwind(|| auto(cycles, args.iter().any(|a| a == "--explorer")));
            restore();
            std::process::exit(if matches!(ok, Ok(true)) { 0 } else { 1 });
        }
        _ => eprintln!("recovery --auto [cycles] [--explorer] | --restore"),
    }
    Ok(())
}
