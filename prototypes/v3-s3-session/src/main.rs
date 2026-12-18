//! Spike S3 (M0) : session réversible. Masque la barre des tâches de Windows (toutes les barres, tous les écrans)
//! sans modifier aucun réglage persistant, et prouve qu'elle revient dans tous les cas :
//!   1. sortie normale d'Azuria ;
//!   2. Azuria tué brutalement (TerminateProcess) : un chien de garde, processus séparé, la restaure ;
//!   3. en fin de banc, l'orchestrateur la restaure de toute façon (idempotent).
//!
//!   s3-session.exe                 orchestre les tests, JSON sur la sortie standard
//!   s3-session.exe --restore       restauration manuelle de secours
//! Modes internes : --shell <ms> (joue « Azuria »), --watchdog <pid>.

use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Barre principale et barres secondaires (une par écran supplémentaire).
fn taskbars() -> Vec<HWND> {
    let mut v = Vec::new();
    unsafe {
        if let Ok(h) = FindWindowW(w!("Shell_TrayWnd"), None) {
            v.push(h);
        }
        let mut after: Option<HWND> = None;
        while let Ok(h) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), None) {
            v.push(h);
            after = Some(h);
        }
    }
    v
}

fn visible_count() -> (usize, usize) {
    let bars = taskbars();
    let vis = bars.iter().filter(|h| unsafe { IsWindowVisible(**h).as_bool() }).count();
    (vis, bars.len())
}

fn set_taskbars(show: bool) {
    for h in taskbars() {
        unsafe {
            let _ = ShowWindow(h, if show { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

fn work_area() -> RECT {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let _ = GetMonitorInfoW(m, &mut mi);
    }
    mi.rcWork
}

/// « Azuria » : masque les barres, lance le chien de garde, tient `ms`, puis restaure (sortie normale).
fn shell(ms: u64) {
    let exe = std::env::current_exe().unwrap();
    let _dog = std::process::Command::new(exe).args(["--watchdog", &std::process::id().to_string()]).spawn();
    std::thread::sleep(Duration::from_millis(300)); // le chien de garde attend avant qu'on touche à quoi que ce soit
    set_taskbars(false);
    let end = Instant::now() + Duration::from_millis(ms);
    // Explorer réaffiche-t-il la barre de lui-même ? On re-masque et on compte.
    let mut reshown = 0;
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
        if visible_count().0 > 0 {
            reshown += 1;
            set_taskbars(false);
        }
    }
    set_taskbars(true);
    println!("{reshown}");
}

/// Chien de garde : attend la fin du processus « Azuria » (normale ou brutale), puis restaure les barres.
fn watchdog(pid: u32) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, INFINITE);
            let _ = CloseHandle(h);
        }
    }
    set_taskbars(true);
}

fn wait_visible(expected: bool, timeout: Duration) -> Option<f64> {
    let t = Instant::now();
    while t.elapsed() < timeout {
        let (vis, total) = visible_count();
        if (expected && vis == total) || (!expected && vis == 0) {
            return Some(t.elapsed().as_secs_f64() * 1000.0);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("--shell") => return shell(args[2].parse().unwrap_or(3000)),
        Some("--watchdog") => return watchdog(args[2].parse().unwrap()),
        Some("--restore") => return set_taskbars(true),
        _ => {}
    }
    let exe = std::env::current_exe().unwrap();
    let (vis0, total) = visible_count();
    let work0 = work_area();

    // 1. Sortie normale.
    let mut child = std::process::Command::new(&exe).args(["--shell", "3000"]).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let hidden_after_ms = wait_visible(false, Duration::from_secs(3));
    let work_hidden = work_area();
    let out = child.wait_with_output_compat();
    let normal_restored_ms = wait_visible(true, Duration::from_secs(3));

    // 2. Kill brutal : le chien de garde doit restaurer.
    let mut child2 = std::process::Command::new(&exe).args(["--shell", "60000"]).spawn().unwrap();
    let hidden2 = wait_visible(false, Duration::from_secs(3)).is_some();
    std::thread::sleep(Duration::from_millis(500));
    let t_kill = Instant::now();
    let _ = child2.kill();
    let killed_restored_ms = wait_visible(true, Duration::from_secs(5)).map(|_| t_kill.elapsed().as_secs_f64() * 1000.0);

    // 3. Filet final, quoi qu'il arrive.
    set_taskbars(true);
    let (vis_end, _) = visible_count();

    // La touche Windows seule ne peut pas être prise par RegisterHotKey (combinaison sans touche).
    let win_alone = unsafe { RegisterHotKey(None, 1, MOD_WIN, 0) };
    let win_alone_ok = win_alone.is_ok();
    if win_alone_ok {
        unsafe {
            let _ = UnregisterHotKey(None, 1);
        }
    }

    println!(
        "{{\"taskbars\":{total},\"visible_before\":{vis0},\"work_area_before\":[{},{},{},{}],\"work_area_hidden\":[{},{},{},{}],\"hide_ms\":{},\"explorer_reshown_during_3s\":{},\"normal_exit_restored_ms\":{},\"kill_hidden\":{hidden2},\"kill_restored_by_watchdog_ms\":{},\"visible_at_end\":{vis_end},\"registerhotkey_win_alone\":{win_alone_ok}}}",
        work0.left, work0.top, work0.right, work0.bottom,
        work_hidden.left, work_hidden.top, work_hidden.right, work_hidden.bottom,
        hidden_after_ms.map(|v| format!("{v:.1}")).unwrap_or("null".into()),
        out.trim(),
        normal_restored_ms.map(|v| format!("{v:.1}")).unwrap_or("null".into()),
        killed_restored_ms.map(|v| format!("{v:.1}")).unwrap_or("null".into()),
    );
}

trait WaitOut {
    fn wait_with_output_compat(&mut self) -> String;
}
impl WaitOut for std::process::Child {
    fn wait_with_output_compat(&mut self) -> String {
        use std::io::Read;
        let _ = self.wait();
        let mut s = String::new();
        if let Some(o) = self.stdout.as_mut() {
            let _ = o.read_to_string(&mut s);
        }
        s
    }
}
