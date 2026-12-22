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

static GROWTH: AtomicUsize = AtomicUsize::new(0);

/// « min 900 700 » : taille minimale en DIP. « fixed 700 500 » : impose toujours sa taille. « late 900 700 » : accepte,
/// puis reprend sa taille après un délai (« late 900 700 600 » : 600 ms). « grow » : agrandit son minimum de 120 DIP à
/// chaque placement. « still » : refuse tout déplacement. « hung » : ne répond plus pendant 4 s. « normal » : accepte tout.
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
            ("grow", WM_WINDOWPOSCHANGING) => {
                let p = &mut *(l.0 as *mut WINDOWPOS);
                if !p.flags.contains(SWP_NOSIZE) {
                    let n = GROWTH.fetch_add(1, SeqCst) as i32;
                    (p.cx, p.cy) = (p.cx.max(px(1) + 120 * n * k / 96), p.cy.max(px(2)));
                }
                return LRESULT(0);
            }
            ("still", WM_WINDOWPOSCHANGING) => {
                let p = &mut *(l.0 as *mut WINDOWPOS);
                if !p.flags.contains(SWP_SHOWWINDOW) {
                    p.flags |= SWP_NOMOVE | SWP_NOSIZE;
                }
                return LRESULT(0);
            }
            // Agrandit d'elle-même de 60 DIP toutes les 700 ms, six fois, quoi qu'on lui demande.
            ("restless", WM_SIZE) if GROWTH.load(SeqCst) == 0 => {
                GROWTH.store(1, SeqCst);
                SetTimer(Some(h), 2, args.get(2).and_then(|v| v.parse().ok()).unwrap_or(700), None);
            }
            ("restless", WM_TIMER) if w.0 == 2 => {
                if GROWTH.fetch_add(1, SeqCst) >= 6 {
                    let _ = KillTimer(Some(h), 2);
                }
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let _ = SetWindowPos(h, None, 0, 0, r.right - r.left + px(1), r.bottom - r.top + px(1), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            ("late", WM_EXITSIZEMOVE | WM_SIZE) => {
                let delay = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(150);
                SetTimer(Some(h), 1, delay, None);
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

/// Ce qu'on a **vérifié** pour chaque fenêtre, en relisant l'écran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    /// À sa place, à la taille demandée (ou plus petite, si elle impose sa taille : elle reste dans sa case).
    Placed,
    /// Elle ne répond pas encore : l'ordre de placement l'attend dans sa file.
    Pending,
    /// Vivante, mais elle refuse de bouger (ou Windows refuse pour elle) : laissée où elle est, hors du pavage.
    Unmanaged,
    Gone,
}

struct Outcome {
    solution: Solution,
    passes: usize,
    worst_call_ms: f64,
    seen: HashMap<Id, Seen>,
    status: Status,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    /// Chaque fenêtre gérée a été relue à sa place.
    Converged,
    /// Au moins une application ne répond pas encore : rien n'est conclu pour elle.
    Waiting,
    /// Essais épuisés : repli appliqué.
    GaveUp,
}

const MAX_PASSES: usize = 4;

/// Passe devant, sans bouger ni prendre le clavier. Un simple HWND_TOP ne suffit pas : Windows ne laisse pas un programme
/// d'arrière-plan dépasser ainsi la fenêtre active. L'aller-retour par « toujours devant » est permis, et ne laisse pas la
/// fenêtre épinglée.
fn raise(h: HWND) {
    for z in [HWND_TOPMOST, HWND_NOTOPMOST] {
        let _ = unsafe { SetWindowPos(h, Some(z), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
    }
}

fn responds(h: HWND) -> bool {
    unsafe { SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 150, None) }.0 != 0
}

/// Place, relit, apprend, corrige. Bornée quoi que fassent les applications : au plus `MAX_PASSES` essais, puis les
/// fenêtres qui n'ont pas cédé flottent à la taille qu'elles ont réellement prise.
fn converge(wins: &[HWND], tree: &Node, area: Rect, k: f64, min: &mut HashMap<Id, Size>) -> Outcome {
    let dip = |v: f64| (v * k).round() as i32;
    let (gap, floor) = (dip(8.0), Size { w: dip(320.0), h: dip(200.0) });
    let mut seen: HashMap<Id, Seen> = HashMap::new();
    let mut refusals: HashMap<Id, usize> = HashMap::new();
    let mut worst_call_ms = 0f64;
    let mut passes = 0;
    loop {
        passes += 1;
        let out: Vec<Id> = seen.iter().filter(|(_, s)| matches!(s, Seen::Gone | Seen::Unmanaged)).map(|(id, _)| *id).collect();
        let solution = Problem { area, gap, floor, min }.solve_without(tree, &out);
        for (list, above) in [(&solution.tiled, false), (&solution.floating, true)] {
            for (id, r) in list {
                let call = Instant::now();
                place(wins[*id], *r, above);
                worst_call_ms = worst_call_ms.max(call.elapsed().as_secs_f64() * 1000.0);
            }
        }
        settle(Duration::from_millis(250), Duration::from_millis(1500));
        let mut changed = false;
        // Chaque observation repart de zéro : « à sa place » au tour d'avant ne prouve rien maintenant.
        seen.retain(|_, s| matches!(s, Seen::Gone | Seen::Unmanaged));
        for (id, want) in solution.tiled.iter().chain(&solution.floating) {
            let h = wins[*id];
            let state = if !unsafe { IsWindow(Some(h)) }.as_bool() {
                Seen::Gone
            } else if !responds(h) {
                Seen::Pending
            } else {
                let Some(got) = visible(h) else {
                    seen.insert(*id, Seen::Unmanaged); // illisible : on ne prétend pas la gérer
                    changed = true;
                    continue;
                };
                let (g, w) = (got.size(), want.size());
                let moved = (got.left - want.left).abs() <= 1 && (got.top - want.top).abs() <= 1;
                if moved && g.w <= w.w + 1 && g.h <= w.h + 1 {
                    Seen::Placed
                } else if moved {
                    // Plus grande que sa case : c'est un minimum, mais seulement s'il tient encore après un instant. Une
                    // taille de passage ne doit pas devenir une contrainte.
                    settle(Duration::from_millis(80), Duration::from_millis(200));
                    if visible(h).is_some_and(|again| again.size() == g) {
                        let known = min.get(id).copied().unwrap_or_default();
                        let next = Size { w: if g.w > w.w + 1 { g.w.max(known.w) } else { known.w }, h: if g.h > w.h + 1 { g.h.max(known.h) } else { known.h } };
                        min.insert(*id, next);
                    }
                    changed = true;
                    continue;
                } else {
                    // Elle répond, mais n'est pas allée où on l'envoyait. Une seconde chance, puis on la laisse.
                    let n = refusals.entry(*id).or_default();
                    *n += 1;
                    changed = true;
                    if *n < 2 {
                        continue;
                    }
                    raise(h); // elle ne peut pas être rangée : au moins, elle n'est pas cachée derrière les autres
                    Seen::Unmanaged
                }
            };
            if matches!(state, Seen::Gone | Seen::Unmanaged) {
                changed = true;
            }
            seen.insert(*id, state);
        }
        if !changed {
            let status = if seen.values().any(|s| *s == Seen::Pending) { Status::Waiting } else { Status::Converged };
            return Outcome { solution, passes, worst_call_ms, seen, status };
        }
        if passes == MAX_PASSES {
            return give_up(wins, tree, area, (gap, floor), min, seen, passes, worst_call_ms);
        }
    }
}

/// Essais épuisés : les fenêtres encore trop grandes flottent, dans l'écran, à leur taille réelle ; les autres se
/// répartissent la place. Un dernier placement, vérifié, sans plus rien demander aux récalcitrantes.
#[allow(clippy::too_many_arguments)]
fn give_up(wins: &[HWND], tree: &Node, area: Rect, (gap, floor): (i32, Size), min: &mut HashMap<Id, Size>, mut seen: HashMap<Id, Seen>, passes: usize, worst_call_ms: f64) -> Outcome {
    let stubborn: Vec<Id> = tree.ids().into_iter().filter(|id| !seen.contains_key(id) || seen[id] == Seen::Unmanaged || seen[id] == Seen::Gone).collect();
    let mut solution = Problem { area, gap, floor, min }.solve_without(tree, &stubborn);
    for (id, r) in solution.tiled.iter().chain(&solution.floating) {
        place(wins[*id], *r, false);
    }
    for id in stubborn {
        if !unsafe { IsWindow(Some(wins[id])) }.as_bool() {
            seen.insert(id, Seen::Gone);
            continue;
        }
        // Vivante mais illisible : elle n'est pas fermée pour autant, seulement hors de notre contrôle.
        let Some(got) = visible(wins[id]) else {
            seen.insert(id, Seen::Unmanaged);
            continue;
        };
        // Déplacée sans être redimensionnée : on ne relance pas la dispute sur sa taille.
        let (s, have) = (got.size(), area.size());
        let left = got.left.clamp(area.left.min(area.right - s.w), (area.right - s.w).max(area.left).min(area.right - s.w.min(have.w)));
        let top = got.top.clamp(area.top, (area.bottom - s.h).max(area.top));
        unsafe {
            let mut outer = RECT::default();
            let _ = GetWindowRect(wins[id], &mut outer);
            let _ = SetWindowPos(wins[id], Some(HWND_TOP), left - (got.left - outer.left), top - (got.top - outer.top), 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
        settle(Duration::from_millis(150), Duration::from_millis(600));
        if let Some(r) = visible(wins[id]) {
            min.insert(id, r.size());
            solution.floating.push((id, r));
            solution.remedies.push(if r.size().w > have.w || r.size().h > have.h { Remedy::Oversized(id) } else { Remedy::Floated(id) });
        }
        seen.insert(id, Seen::Unmanaged);
    }
    Outcome { solution, passes, worst_call_ms, seen, status: Status::GaveUp }
}

/// Après le placement, l'écran vit : une application peut reprendre sa taille bien plus tard. On réagit à l'événement,
/// au plus trois fois par fenêtre ; ensuite elle flotte. Aucun réveil tant que rien ne bouge.
fn supervise(wins: &[HWND], tree: &Node, area: Rect, k: f64, min: &mut HashMap<Id, Size>, mut o: Outcome, during: Duration) -> (Outcome, usize) {
    let end = Instant::now() + during;
    let mut corrections = 0;
    let mut moves = MOVES.load(SeqCst);
    while Instant::now() < end {
        settle(Duration::from_millis(100), Duration::from_millis(150));
        let now = MOVES.load(SeqCst);
        if now == moves {
            continue;
        }
        moves = now;
        let mut broken = false;
        for (id, want) in &o.solution.tiled {
            let Some(got) = visible(wins[*id]).filter(|_| o.seen.get(id) == Some(&Seen::Placed)) else { continue };
            let (g, w) = (got.size(), want.size());
            if g.w > w.w + 1 || g.h > w.h + 1 {
                // Elle avait accepté, puis repris sa taille : c'est son vrai minimum. Retenu maintenant, car au prochain
                // placement elle fera de nouveau semblant d'accepter.
                let known = min.get(id).copied().unwrap_or_default();
                min.insert(*id, Size { w: if g.w > w.w + 1 { g.w.max(known.w) } else { known.w }, h: if g.h > w.h + 1 { g.h.max(known.h) } else { known.h } });
                broken = true;
            }
            broken |= (got.left - want.left).abs() > 1 || (got.top - want.top).abs() > 1;
        }
        // Une flottante qui grossit encore ne doit pas sortir de l'écran : on la déplace, sans discuter sa taille.
        let strayed = o.solution.floating.iter().any(|(id, want)| visible(wins[*id]).is_some_and(|g| g != *want && !area.contains(&g)));
        if strayed {
            corrections = corrections.max(3);
            broken = true;
        }
        if broken {
            corrections += 1;
            o = if corrections <= 3 {
                converge(wins, tree, area, k, min)
            } else {
                // Elle recommence sans fin : elle flotte à la taille qu'elle veut, et on ne la redimensionne plus.
                let dip = |v: f64| (v * k).round() as i32;
                let restless = |id: &Id, want: &Rect| visible(wins[*id]).is_some_and(|g| g.size() != want.size());
                let calm = o.solution.tiled.iter().filter(|(id, want)| !restless(id, want)).map(|(id, _)| (*id, Seen::Placed)).collect();
                give_up(wins, tree, area, (dip(8.0), Size { w: dip(320.0), h: dip(200.0) }), min, calm, o.passes, o.worst_call_ms)
            };
            moves = MOVES.load(SeqCst);
        }
    }
    (o, corrections)
}

fn click(x: i32, y: i32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let button = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
    unsafe {
        let mut home = POINT::default();
        let _ = GetCursorPos(&mut home);
        let _ = SetCursorPos(x, y);
        std::thread::sleep(Duration::from_millis(60));
        SendInput(&[button(MOUSEEVENTF_LEFTDOWN), button(MOUSEEVENTF_LEFTUP)], size_of::<INPUT>() as i32);
        std::thread::sleep(Duration::from_millis(60));
        let _ = SetCursorPos(home.x, home.y);
    }
}

/// Fenêtre plus grande que l'écran : elle ne peut pas être entièrement visible, mais tout son contenu doit rester
/// atteignable. Azuria la fait glisser d'un bord à l'autre, et un vrai clic sur « Fermer » doit la fermer.
fn recover_oversized(h: HWND, area: Rect, screen: Rect, k: f64) -> bool {
    let reach = |left: bool, top: bool| {
        let Some(s) = visible(h).map(|r| r.size()) else { return false };
        let x = if left { area.left } else { area.right - s.w };
        let y = if top { area.top } else { area.bottom - s.h };
        place(h, Rect { left: x, top: y, right: x + s.w, bottom: y + s.h }, true);
        settle(Duration::from_millis(120), Duration::from_millis(600));
        visible(h).is_some_and(|r| (r.left - x).abs() <= 1 && (r.top - y).abs() <= 1)
    };
    let edges = reach(true, true) && reach(true, false) && reach(false, false) && reach(false, true);
    let Some(r) = visible(h).filter(|_| edges && close_button_reachable(h, screen, k)) else { return false };
    click(r.right - (20.0 * k) as i32, r.top + (14.0 * k) as i32);
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end && unsafe { IsWindow(Some(h)) }.as_bool() {
        std::thread::sleep(Duration::from_millis(10));
    }
    !unsafe { IsWindow(Some(h)) }.as_bool()
}

/// Les boutons de la barre de titre sont-ils vraiment atteignables ? On demande à la fenêtre elle-même ce qu'il y a sous le
/// point où se trouve « Fermer », et ce point doit être sur l'écran.
fn close_button_reachable(h: HWND, screen: Rect, k: f64) -> bool {
    let Some(r) = visible(h) else { return false };
    let (x, y) = (r.right - (20.0 * k) as i32, r.top + (14.0 * k) as i32);
    if x < screen.left || x >= screen.right || y < screen.top || y >= screen.bottom {
        return false;
    }
    // Le clic irait-il vraiment à cette fenêtre, ou à une autre posée dessus ?
    let top = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) };
    if top != h {
        return false;
    }
    let mut hit = 0usize;
    let point = LPARAM(((y as u16 as u32) << 16 | x as u16 as u32) as i32 as isize);
    unsafe { SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), point, SMTO_ABORTIFHUNG, 200, Some(&mut hit)) };
    hit as u32 == HTCLOSE
}

// --- Scénarios -------------------------------------------------------------------------------------------------------

struct Scenario {
    name: &'static str,
    windows: &'static [&'static str],
    kill: Option<usize>,
    /// Issue attendue : le banc vérifie aussi que le repli a lieu quand il le faut.
    ends: Status,
}

const fn scenario(name: &'static str, windows: &'static [&'static str]) -> Scenario {
    Scenario { name, windows, kill: None, ends: Status::Converged }
}

const SCENARIOS: &[Scenario] = &[
    scenario("ratio ajusté", &["normal", "min 900 500"]),
    scenario("cas du 18 décembre (débordait)", &["normal", "normal", "min 900 700"]),
    scenario("axe inversé", &["min 900 300", "min 900 300"]),
    scenario("deux exigeantes : une flotte", &["normal", "min 1000 700", "normal", "min 1040 700"]),
    scenario("plus grande que l'écran", &["normal", "min 1800 1000"]),
    scenario("taille imposée", &["normal", "fixed 700 500", "normal"]),
    scenario("reprend sa taille après 150 ms", &["normal", "normal", "late 900 700 150"]),
    scenario("reprend sa taille après 900 ms", &["normal", "normal", "late 900 700 900"]),
    Scenario { name: "minimum qui grandit à chaque essai", windows: &["normal", "grow 800 500"], kill: None, ends: Status::GaveUp },
    Scenario { name: "regrossit sans fin après coup", windows: &["normal", "restless 60 700", "normal"], kill: None, ends: Status::GaveUp },
    scenario("vivante, refuse tout déplacement", &["normal", "still", "normal"]),
    scenario("application bloquée 4 s", &["normal", "hung", "normal"]),
    Scenario { name: "fermée pendant le placement", windows: &["normal", "normal", "min 900 700"], kill: Some(1), ends: Status::Converged },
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
    // Le banc juge ce qui est atteignable à la souris : ses fenêtres doivent être devant celles de la session. Sinon, il
    // ne conclut pas.
    for h in &wins {
        raise(*h);
    }
    settle(Duration::from_millis(80), Duration::from_millis(300));
    let front = wins.iter().any(|h| visible(*h).is_some_and(|r| unsafe { GetAncestor(WindowFromPoint(POINT { x: r.left + 40, y: r.bottom - 20 }), GA_ROOT) } == *h));
    if !front {
        for c in &mut children {
            let _ = c.kill();
        }
        eprintln!("une autre fenêtre reste devant : banc non concluant, à relancer");
        std::process::exit(4);
    }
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
    // Fermée **pendant** le placement : 100 ms après le premier ordre, entre l'envoi et la vérification.
    let victim = s.kill.map(|i| {
        let mut c = children.remove(i);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            let _ = c.kill();
            let _ = c.wait();
        })
    });
    let start = Instant::now();
    let o = converge(&wins, &tree, area, k, &mut min);
    let total_ms = start.elapsed().as_secs_f64() * 1000.0;
    if let Some(v) = victim {
        let _ = v.join();
    }
    let pending = o.seen.values().filter(|s| **s == Seen::Pending).count();
    let mut resumed_ms = 0.0;
    if let Some(i) = s.windows.iter().position(|w| *w == "hung") {
        // Elle se réveille et prend sa place, sans nouvel ordre : on attend qu'elle réponde, pas une durée fixe.
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline && !responds(wins[i]) {}
        settle(Duration::from_millis(300), Duration::from_secs(2));
        resumed_ms = start.elapsed().as_secs_f64() * 1000.0;
    }
    let hung = o.status == Status::Waiting;
    // Réveillée : on relit tout, comme pour n'importe quel placement, au lieu de supposer.
    let o = if hung { converge(&wins, &tree, area, k, &mut min) } else { o };
    let watch = if s.windows.iter().any(|w| w.starts_with("restless")) { 6000 } else { 1800 };
    let (o, corrections) = supervise(&wins, &tree, area, k, &mut min, o, Duration::from_millis(watch));
    // Repos : plus aucun mouvement pendant 1 s.
    let before = MOVES.load(SeqCst);
    settle(Duration::from_secs(1), Duration::from_millis(1100));
    let moves_at_rest = MOVES.load(SeqCst) - before;

    let mut lines = Vec::new();
    let mut ok = moves_at_rest == 0 && o.worst_call_ms < 100.0 && o.status == s.ends && hung == s.windows.contains(&"hung");
    let mut tiled: Vec<Rect> = Vec::new();
    let placed = o.solution.tiled.iter().map(|x| (x, "pavée")).chain(o.solution.floating.iter().map(|x| (x, "flottante")));
    let mut all: Vec<(Id, Rect, &str)> = placed.filter(|(x, _)| o.seen.get(&x.0) != Some(&Seen::Gone)).map(|(x, how)| (x.0, x.1, how)).collect();
    for (id, state) in &o.seen {
        if *state == Seen::Unmanaged && !all.iter().any(|a| a.0 == *id)
            && let Some(r) = visible(wins[*id])
        {
            all.push((*id, r, "laissée sur place"));
        }
    }
    // Validation indépendante du solveur : tous les rectangles sont relus à l'écran, et comparés deux à deux.
    let real: Vec<(Id, Rect)> = all.iter().filter_map(|a| visible(wins[a.0]).map(|r| (a.0, r))).collect();
    let oversized_ids: Vec<Id> = o.solution.remedies.iter().filter_map(|r| if let Remedy::Oversized(id) = r { Some(*id) } else { None }).collect();
    for (id, want, how) in &all {
        let Some(got) = visible(wins[*id]) else {
            ok = false;
            continue;
        };
        let oversized = o.solution.remedies.contains(&Remedy::Oversized(*id));
        let reachable = close_button_reachable(wins[*id], screen, k);
        let inside = screen.contains(&got);
        let overlap = *how == "pavée" && tiled.iter().any(|t| t.overlaps(&got));
        // Ce qu'elle recouvre vraiment, dit tel quel : normal pour une flottante, une dégradation connue pour une fenêtre
        // qui refuse de bouger. Interdit entre fenêtres pavées.
        let covers: Vec<&str> = real.iter().filter(|(o, r)| o != id && r.overlaps(&got)).map(|(o, _)| s.windows[*o]).collect();
        let in_place = (got.left - want.left).abs() <= 1 && (got.top - want.top).abs() <= 1 && got.size().w <= want.size().w + 1 && got.size().h <= want.size().h + 1;
        ok &= in_place || *how == "laissée sur place";
        let smaller = (got.size().w < want.size().w - 1 || got.size().h < want.size().h - 1) && *how == "pavée";
        // Un bouton caché sous une flottante reste à un clic : activer la fenêtre la ramène devant. Caché sous une fenêtre
        // pavée, il serait perdu : c'est interdit.
        let under_floating = *how == "pavée" && all.iter().any(|(o, _, h)| o != id && *h != "pavée" && visible(wins[*o]).is_some_and(|r| r.overlaps(&got)));
        ok &= (reachable || under_floating) && (inside || oversized) && !overlap;
        if *how == "pavée" {
            tiled.push(got);
        }
        lines.push(format!(
            "{{\"window\":{:?},\"state\":{how:?},\"target\":{},\"actual\":{},\"inside_screen\":{inside},\"close_button_reachable\":{reachable},\"in_place\":{in_place},\"covers\":{covers:?},\"smaller_than_its_cell\":{smaller},\"bigger_than_screen\":{oversized}}}",
            s.windows[*id], json(*want), json(got)
        ));
    }
    let gone = o.seen.values().filter(|s| **s == Seen::Gone).count();
    ok &= lines.len() + gone == wins.len() && gone == s.kill.iter().count();
    let recovered: Vec<bool> = oversized_ids.iter().map(|id| recover_oversized(wins[*id], area, screen, k)).collect();
    ok &= recovered.iter().all(|r| *r) && recovered.len() == s.windows.iter().filter(|w| **w == "min 1800 1000").count();
    for c in &mut children {
        let _ = c.kill();
        let _ = c.wait();
    }
    let line = format!(
        "{{\"scenario\":{:?},\"ok\":{ok},\"status\":\"{:?}\",\"oversized_every_edge_reached_then_closed_by_click\":{recovered:?},\"passes\":{},\"later_corrections\":{corrections},\"remedies\":{:?},\"first_layout_ms\":{total_ms:.0},\"pending_at_first_layout\":{pending},\"last_window_placed_ms\":{},\"slowest_call_ms\":{:.1},\"moves_at_rest\":{moves_at_rest},\"closed\":{gone},\"windows\":[{}]}}",
        s.name, o.status, o.passes, format!("{:?}", o.solution.remedies), if resumed_ms > 0.0 { format!("{resumed_ms:.0}") } else { "null".into() }, o.worst_call_ms, lines.join(",")
    );
    (ok, line)
}

/// Azuria masque les barres : le pavage utilise alors tout l'écran. Barre visible : la zone de travail de Windows, sinon
/// des commandes resteraient cachées dessous.
fn usable(mi: &MONITORINFO) -> RECT {
    let bar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) };
    if bar.is_ok_and(|h| unsafe { IsWindowVisible(h) }.as_bool()) { mi.rcWork } else { mi.rcMonitor }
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
    let r = usable(&mi);
    let screen = Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    let results: Vec<(bool, String)> = SCENARIOS.iter().map(|s| run(s, screen, dx as f64 / 96.0)).collect();
    let _ = unsafe { UnhookWinEvent(hook) };
    let ok = results.iter().all(|r| r.0);
    let lines: Vec<String> = results.into_iter().map(|r| r.1).collect();
    println!("{{\"ok\":{ok},\"screen\":{},\"scale\":{},\"scenarios\":[\n{}\n]}}", json(screen), dx as f64 / 96.0, lines.join(",\n"));
    std::process::exit(if ok { 0 } else { 1 });
}
