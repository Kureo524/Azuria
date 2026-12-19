//! Spike S2, suite : une application refuse la taille demandée. Le banc ouvre ses propres fenêtres (une par processus),
//! les pave avec `s2_windows`, relit leur taille réelle, corrige, et vérifie que rien ne déborde ni n'oscille.
//! Il ne touche à aucune autre fenêtre.
//!
//!   minsize.exe > resultats/minsize.json

use s2_windows::{Id, Node, Problem, Rect, Remedy, Size, Solution};
use std::collections::HashMap;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

// --- Fenêtres de test ----------------------------------------------------------------------------------------------

/// « min 900 700 » : taille minimale en DIP. « fixed 700 500 » : impose toujours sa taille. « late 900 700 » : accepte,
/// puis reprend sa taille 150 ms plus tard. « hung » : ne répond plus pendant 4 s. « normal » : accepte tout.
unsafe extern "system" fn client_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let args: Vec<String> = std::env::args().skip(2).collect();
        let k = GetDpiForWindow(h).max(96) as i32;
        let px = |i: usize| args.get(i).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0) * k / 96;
        match (args[0].as_str(), m) {
            ("min", WM_GETMINMAXINFO) => {
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(1), y: px(2) };
                return LRESULT(0);
            }
            ("fixed", WM_WINDOWPOSCHANGING) => {
                let p = &mut *(l.0 as *mut WINDOWPOS);
                if !p.flags.contains(SWP_NOSIZE) {
                    (p.cx, p.cy) = (px(1), px(2));
                }
                return LRESULT(0);
            }
            ("late", WM_EXITSIZEMOVE | WM_SIZE) => {
                SetTimer(Some(h), 1, 150, None);
            }
            ("late", WM_TIMER) => {
                let _ = KillTimer(Some(h), 1);
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                if r.right - r.left < px(1) || r.bottom - r.top < px(2) {
                    let _ = SetWindowPos(h, None, 0, 0, (r.right - r.left).max(px(1)), (r.bottom - r.top).max(px(2)), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            (_, WM_DESTROY) => PostQuitMessage(0),
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}

fn client() -> Result<()> {
    unsafe {
        let args: Vec<String> = std::env::args().skip(2).collect();
        let inst = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(client_proc),
            hInstance: inst.into(),
            lpszClassName: w!("AzuriaS2MinSize"),
            hbrBackground: HBRUSH(GetStockObject(GRAY_BRUSH).0),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let title = HSTRING::from(format!("S2 {}", args.join(" ")));
        let h = CreateWindowExW(WS_EX_NOACTIVATE, w!("AzuriaS2MinSize"), &title, WS_OVERLAPPEDWINDOW, 200, 150, 800, 500, None, None, Some(inst.into()), None)?;
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        let mut msg = MSG::default();
        let mut hang = args[0] == "hung";
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
            if hang && msg.message == WM_TIMER {
                hang = false;
                std::thread::sleep(Duration::from_secs(4));
            }
            if hang {
                SetTimer(Some(h), 9, 300, None);
            }
        }
        Ok(())
    }
}

// --- Adaptateur ------------------------------------------------------------------------------------------------------

fn visible(h: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, size_of::<RECT>() as u32).ok()? };
    Some(Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
}

/// Asynchrone (`SWP_ASYNCWINDOWPOS`) : une application bloquée ne bloque pas Azuria. `false` si Windows refuse, par
/// exemple parce que la fenêtre vient de disparaître ou qu'elle est élevée.
fn place(h: HWND, want: Rect, above: bool) -> bool {
    unsafe {
        let mut outer = RECT::default();
        let Some(vis) = visible(h) else { return false };
        if GetWindowRect(h, &mut outer).is_err() {
            return false;
        }
        let (l, t) = (vis.left - outer.left, vis.top - outer.top);
        let (r, b) = (outer.right - vis.right, outer.bottom - vis.bottom);
        let z = if above { SWP_NOACTIVATE } else { SWP_NOACTIVATE | SWP_NOZORDER };
        let size = want.size();
        SetWindowPos(h, Some(HWND_TOP), want.left - l, want.top - t, size.w + l + r, size.h + t + b, z | SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER).is_ok()
    }
}

static MOVES: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn on_move(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    let mut class = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut class) } as usize;
    if object == OBJID_WINDOW.0 && String::from_utf16_lossy(&class[..n]) == "AzuriaS2MinSize" {
        MOVES.fetch_add(1, SeqCst);
    }
}

/// Attend que plus rien ne bouge pendant `quiet` (au plus `max`). Rend la durée.
fn settle(quiet: Duration, max: Duration) -> Duration {
    let start = Instant::now();
    let mut last = (MOVES.load(SeqCst), Instant::now());
    let mut msg = MSG::default();
    while last.1.elapsed() < quiet && start.elapsed() < max {
        unsafe {
            MsgWaitForMultipleObjects(None, false, 10, QS_ALLINPUT);
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        let now = MOVES.load(SeqCst);
        if now != last.0 {
            last = (now, Instant::now());
        }
    }
    start.elapsed()
}

struct Outcome {
    solution: Solution,
    passes: usize,
    worst_call_ms: f64,
    refused: Vec<Id>,
}

const MAX_PASSES: usize = 4;

/// Place, relit, apprend, corrige. Chaque passage apprend au moins un minimum plus grand, sinon on s'arrête ; au
/// dernier, ce qui résiste encore devient flottant. La boucle est donc bornée, quoi que fassent les applications.
fn converge(wins: &[HWND], tree: &Node, area: Rect, k: f64, min: &mut HashMap<Id, Size>) -> Outcome {
    let dip = |v: f64| (v * k).round() as i32;
    let (gap, floor) = (dip(8.0), Size { w: dip(320.0), h: dip(200.0) });
    let mut tree = Some(tree.clone());
    let mut gone = Vec::new();
    let mut worst_call_ms = 0f64;
    let mut passes = 0;
    loop {
        passes += 1;
        let Some(t) = &tree else { return Outcome { solution: Solution::default(), passes, worst_call_ms, refused: gone } };
        let solution = Problem { area, gap, floor, min }.solve(t);
        let mut refused = Vec::new();
        for (list, above) in [(&solution.tiled, false), (&solution.floating, true)] {
            for (id, r) in list {
                let call = Instant::now();
                if !place(wins[*id], *r, above) {
                    refused.push(*id);
                }
                worst_call_ms = worst_call_ms.max(call.elapsed().as_secs_f64() * 1000.0);
            }
        }
        settle(Duration::from_millis(250), Duration::from_millis(1500));
        let mut learned = false;
        for (id, want) in solution.tiled.iter().chain(&solution.floating) {
            let Some(got) = visible(wins[*id]) else { continue };
            let (g, w) = (got.size(), want.size());
            let known = min.get(id).copied().unwrap_or_default();
            // Une application bloquée n'a pas encore bougé : ce n'est pas un refus.
            let moved = (got.left - want.left).abs() <= 1 && (got.top - want.top).abs() <= 1;
            let next = Size { w: if g.w > w.w + 1 { g.w } else { known.w }, h: if g.h > w.h + 1 { g.h } else { known.h } };
            if moved && (next.w > known.w || next.h > known.h) {
                min.insert(*id, Size { w: next.w.max(known.w), h: next.h.max(known.h) });
                learned = true;
            }
        }
        for id in &refused {
            tree = tree.take().and_then(|t| t.remove(*id));
            gone.push(*id);
        }
        if (!learned && refused.is_empty()) || passes == MAX_PASSES {
            return Outcome { solution, passes, worst_call_ms, refused: gone };
        }
    }
}

// --- Scénarios -------------------------------------------------------------------------------------------------------

struct Scenario {
    name: &'static str,
    windows: &'static [&'static str],
    kill: Option<usize>,
}

const SCENARIOS: &[Scenario] = &[
    Scenario { name: "ratio ajusté", windows: &["normal", "min 900 500"], kill: None },
    Scenario { name: "cas du 18 décembre (débordait)", windows: &["normal", "normal", "min 900 700"], kill: None },
    Scenario { name: "axe inversé", windows: &["min 900 300", "min 900 300"], kill: None },
    Scenario { name: "deux exigeantes : une flotte", windows: &["normal", "min 1000 700", "normal", "min 1040 700"], kill: None },
    Scenario { name: "plus grande que l'écran", windows: &["normal", "min 1800 1000"], kill: None },
    Scenario { name: "taille imposée", windows: &["normal", "fixed 700 500", "normal"], kill: None },
    Scenario { name: "reprend sa taille après coup", windows: &["normal", "normal", "late 900 700"], kill: None },
    Scenario { name: "application bloquée 4 s", windows: &["normal", "hung", "normal"], kill: None },
    Scenario { name: "fermée pendant le placement", windows: &["normal", "normal", "min 900 700"], kill: Some(1) },
];

fn find(pid: u32) -> Option<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        let out = unsafe { &mut *(l.0 as *mut (u32, Option<HWND>)) };
        if pid == out.0 && unsafe { IsWindowVisible(h) }.as_bool() {
            out.1 = Some(h);
            return false.into();
        }
        true.into()
    }
    let mut data = (pid, None);
    let _ = unsafe { EnumWindows(Some(cb), LPARAM(&mut data as *mut _ as isize)) };
    data.1
}

fn json(r: Rect) -> String {
    format!("[{},{},{},{}]", r.left, r.top, r.right, r.bottom)
}

fn run(s: &Scenario, screen: Rect, k: f64) -> (bool, String) {
    let exe = std::env::current_exe().expect("exe");
    let mut children: Vec<Child> = s.windows.iter().map(|w| Command::new(&exe).arg("--client").args(w.split(' ')).spawn().expect("client")).collect();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut wins: Vec<Option<HWND>> = vec![None; children.len()];
    while wins.iter().any(Option::is_none) && Instant::now() < deadline {
        for (w, c) in wins.iter_mut().zip(&children) {
            *w = w.or_else(|| find(c.id()));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let wins: Vec<HWND> = wins.into_iter().flatten().collect();
    assert_eq!(wins.len(), children.len(), "fenêtre de test absente");
    if s.windows.contains(&"hung") {
        std::thread::sleep(Duration::from_millis(600)); // elle est maintenant bloquée
    }
    // Rectangle de l'écran, pas la zone de travail (constat S3) : cadre de 6 DIP + écart de 8 DIP.
    let m = (14.0 * k).round() as i32;
    let area = Rect { left: screen.left + m, top: screen.top + m, right: screen.right - m, bottom: screen.bottom - m };
    let mut tree = Node::Leaf(0);
    for i in 1..wins.len() {
        tree = tree.insert(i, area.size());
    }
    let mut min = HashMap::new();
    if let Some(i) = s.kill {
        let _ = children[i].kill();
        let _ = children[i].wait();
    }
    let start = Instant::now();
    let mut o = converge(&wins, &tree, area, k, &mut min);
    let total_ms = start.elapsed().as_secs_f64() * 1000.0;
    if s.windows.contains(&"hung") {
        // Elle se réveille et prend sa place, sans nouvel ordre : on attend qu'elle réponde, pas une durée fixe.
        let i = s.windows.iter().position(|w| *w == "hung").expect("fenêtre bloquée");
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline
            && unsafe { SendMessageTimeoutW(wins[i], WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, None) }.0 == 0
        {}
        settle(Duration::from_millis(300), Duration::from_secs(2));
    }
    // Repos : plus aucun mouvement pendant 1 s.
    let before = MOVES.load(SeqCst);
    settle(Duration::from_secs(1), Duration::from_millis(1100));
    let moves_at_rest = MOVES.load(SeqCst) - before;

    let mut lines = Vec::new();
    let mut ok = moves_at_rest == 0 && o.worst_call_ms < 100.0;
    let mut tiled: Vec<Rect> = Vec::new();
    o.solution.tiled.retain(|(id, _)| !o.refused.contains(id));
    for (list, floating) in [(&o.solution.tiled, false), (&o.solution.floating, true)] {
        for (id, want) in list {
            let Some(got) = visible(wins[*id]) else {
                ok = false;
                continue;
            };
            let oversized = o.solution.remedies.contains(&Remedy::Oversized(*id));
            // Barre de titre et boutons atteignables, même pour une fenêtre plus grande que l'écran.
            let usable = if oversized { got.top >= screen.top && got.right <= screen.right } else { screen.contains(&got) };
            let overlap = !floating && tiled.iter().any(|t| t.overlaps(&got));
            ok &= usable && !overlap;
            if !floating {
                tiled.push(got);
            }
            lines.push(format!(
                "{{\"window\":{:?},\"floating\":{floating},\"oversized\":{oversized},\"target\":{},\"actual\":{},\"usable\":{usable},\"overlap\":{overlap}}}",
                s.windows[*id], json(*want), json(got)
            ));
        }
    }
    ok &= lines.len() + o.refused.len() == wins.len() && o.refused.len() == s.kill.iter().count();
    for c in &mut children {
        let _ = c.kill();
        let _ = c.wait();
    }
    let line = format!(
        "{{\"scenario\":{:?},\"ok\":{ok},\"passes\":{},\"remedies\":{:?},\"converged_ms\":{total_ms:.0},\"slowest_call_ms\":{:.1},\"moves_at_rest\":{moves_at_rest},\"refused_by_windows\":{},\"windows\":[{}]}}",
        s.name, o.passes, format!("{:?}", o.solution.remedies), o.worst_call_ms, o.refused.len(), lines.join(",")
    );
    (ok, line)
}

fn main() -> Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    if std::env::args().nth(1).as_deref() == Some("--client") {
        return client();
    }
    let hook = unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_move), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
    if hook.is_invalid() {
        return Err(Error::from_thread());
    }
    let mon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(mon, &mut mi).ok()? };
    let (mut dx, mut dy) = (0, 0);
    unsafe { GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy)? };
    let r = mi.rcMonitor;
    let screen = Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    let results: Vec<(bool, String)> = SCENARIOS.iter().map(|s| run(s, screen, dx as f64 / 96.0)).collect();
    let _ = unsafe { UnhookWinEvent(hook) };
    let ok = results.iter().all(|r| r.0);
    let lines: Vec<String> = results.into_iter().map(|r| r.1).collect();
    println!("{{\"ok\":{ok},\"screen\":{},\"scale\":{},\"scenarios\":[\n{}\n]}}", json(screen), dx as f64 / 96.0, lines.join(",\n"));
    std::process::exit(if ok { 0 } else { 1 });
}
