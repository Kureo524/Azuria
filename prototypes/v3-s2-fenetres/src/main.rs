//! Spike S2 (M0) : découverte, événements, pavage et règles des fenêtres, sans injection.
//!
//! Le banc ne touche qu'aux fenêtres qu'il ouvre lui-même : un processus « client » (ce même exe avec `--client`)
//! qui crée des fenêtres de types différents, plus une fenêtre de la Table des caractères (`charmap.exe`, Win32
//! classique). Il mesure, puis remet tout en place et ferme ce qu'il a ouvert.
//!
//!   s2-windows.exe > resultats.json

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

// --- Processus client : des fenêtres de test de chaque catégorie -----------------------------------------------

unsafe extern "system" fn client_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_GETMINMAXINFO {
            let mut title = [0u16; 64];
            let n = GetWindowTextW(h, &mut title);
            if String::from_utf16_lossy(&title[..n as usize]).contains("MinSize") {
                let mmi = &mut *(l.0 as *mut MINMAXINFO);
                let k = GetDpiForWindow(h) as i32;
                mmi.ptMinTrackSize = POINT { x: 900 * k / 96, y: 700 * k / 96 };
                return LRESULT(0);
            }
        }
        if m == WM_DESTROY {
            PostQuitMessage(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}

fn client() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(client_proc),
            hInstance: inst.into(),
            lpszClassName: w!("AzuriaS2Client"),
            hbrBackground: HBRUSH(GetStockObject(GRAY_BRUSH).0),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let mk = |title: PCWSTR, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, owner: Option<HWND>| {
            CreateWindowExW(ex, w!("AzuriaS2Client"), title, style | WS_VISIBLE, 100, 100, 500, 400, owner, None, Some(inst.into()), None)
        };
        let a = mk(w!("S2 Normal A"), WINDOW_EX_STYLE(0), WS_OVERLAPPEDWINDOW, None)?;
        mk(w!("S2 Normal B"), WINDOW_EX_STYLE(0), WS_OVERLAPPEDWINDOW, None)?;
        mk(w!("S2 MinSize 900x700"), WINDOW_EX_STYLE(0), WS_OVERLAPPEDWINDOW, None)?;
        mk(w!("S2 Tool"), WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, None)?;
        mk(w!("S2 Dialog"), WS_EX_DLGMODALFRAME, WS_CAPTION | WS_SYSMENU, Some(a))?;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

// --- Découverte et règles ----------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Win {
    hwnd: HWND,
    pid: u32,
    title: String,
    class: String,
    managed: bool,
    reason: &'static str,
}

fn text(h: HWND) -> (String, String) {
    unsafe {
        let mut t = [0u16; 256];
        let n = GetWindowTextW(h, &mut t);
        let mut c = [0u16; 256];
        let m = GetClassNameW(h, &mut c);
        (String::from_utf16_lossy(&t[..n as usize]), String::from_utf16_lossy(&c[..m as usize]))
    }
}

/// Règles de la spec WINDOW_MANAGEMENT : seules les fenêtres principales normales sont pavées.
fn classify(h: HWND) -> (bool, &'static str) {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return (false, "invisible");
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        if cloaked != 0 {
            return (false, "cloaked (autre bureau ou appli UWP suspendue)");
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
        let style = WINDOW_STYLE(GetWindowLongPtrW(h, GWL_STYLE) as u32);
        if ex.contains(WS_EX_TOOLWINDOW) {
            return (false, "fenêtre d'outil");
        }
        if !GetWindow(h, GW_OWNER).unwrap_or_default().is_invalid() {
            return (false, "fenêtre possédée (dialogue)");
        }
        if ex.contains(WS_EX_DLGMODALFRAME) {
            return (false, "cadre de dialogue");
        }
        if !style.contains(WS_THICKFRAME) {
            return (false, "taille fixe");
        }
        (true, "fenêtre principale redimensionnable")
    }
}

fn discover(pids: &[u32]) -> Vec<Win> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut all as *mut _ as isize));
    }
    all.into_iter()
        .filter_map(|h| {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if !pids.contains(&pid) {
                return None;
            }
            let (title, class) = text(h);
            if title.is_empty() {
                return None;
            }
            let (managed, reason) = classify(h);
            Some(Win { hwnd: h, pid, title, class, managed, reason })
        })
        .collect()
}

// --- Événements (hors contexte : aucune DLL chargée dans les autres processus) -----------------------------------

static EVENTS: Mutex<Vec<(u32, isize, f64)>> = Mutex::new(Vec::new());
static START: Mutex<Option<Instant>> = Mutex::new(None);

fn now_ms() -> f64 {
    START.lock().unwrap().map(|t| t.elapsed().as_secs_f64() * 1000.0).unwrap_or(0.0)
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, event: u32, h: HWND, id_object: i32, _: i32, _: u32, _: u32) {
    if id_object != OBJID_WINDOW.0 {
        return;
    }
    EVENTS.lock().unwrap().push((event, h.0 as isize, now_ms()));
}

fn pump(d: Duration) {
    let end = Instant::now() + d;
    let mut msg = MSG::default();
    while Instant::now() < end {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

// --- Pavage : arbre binaire (logique pure) -------------------------------------------------------------------------

#[derive(Debug)]
enum Node {
    Leaf(usize),
    Split { vertical: bool, ratio: f32, a: Box<Node>, b: Box<Node> },
}

/// Insère une fenêtre en coupant la dernière feuille, axe selon la forme de la région (spec : subdivision dynamique).
fn insert(node: Node, id: usize, w: f32, h: f32) -> Node {
    match node {
        Node::Leaf(old) => Node::Split { vertical: w >= h, ratio: 0.5, a: Box::new(Node::Leaf(old)), b: Box::new(Node::Leaf(id)) },
        Node::Split { vertical, ratio, a, b } => {
            let (bw, bh) = if vertical { (w * (1.0 - ratio), h) } else { (w, h * (1.0 - ratio)) };
            Node::Split { vertical, ratio, a, b: Box::new(insert(*b, id, bw, bh)) }
        }
    }
}

fn layout(node: &Node, r: RECT, gap: i32, out: &mut HashMap<usize, RECT>) {
    match node {
        Node::Leaf(i) => {
            out.insert(*i, r);
        }
        Node::Split { vertical, ratio, a, b } => {
            if *vertical {
                let mid = r.left + ((r.right - r.left - gap) as f32 * ratio) as i32;
                layout(a, RECT { right: mid, ..r }, gap, out);
                layout(b, RECT { left: mid + gap, ..r }, gap, out);
            } else {
                let mid = r.top + ((r.bottom - r.top - gap) as f32 * ratio) as i32;
                layout(a, RECT { bottom: mid, ..r }, gap, out);
                layout(b, RECT { top: mid + gap, ..r }, gap, out);
            }
        }
    }
}

/// Rectangle visible (sans les bordures invisibles de DWM).
fn visible_rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, size_of::<RECT>() as u32).is_err() {
            let _ = GetWindowRect(h, &mut r);
        }
    }
    r
}

/// Place un lot de fenêtres en une transaction DeferWindowPos, en compensant les bordures invisibles.
fn place(targets: &[(HWND, RECT)]) -> Result<f64> {
    let t = Instant::now();
    unsafe {
        let mut hdwp = BeginDeferWindowPos(targets.len() as i32)?;
        for (h, want) in targets {
            if IsZoomed(*h).as_bool() || IsIconic(*h).as_bool() {
                let _ = ShowWindow(*h, SW_RESTORE);
            }
            let mut outer = RECT::default();
            GetWindowRect(*h, &mut outer)?;
            let vis = visible_rect(*h);
            let (dl, dt, dr, db) = (vis.left - outer.left, vis.top - outer.top, outer.right - vis.right, outer.bottom - vis.bottom);
            hdwp = DeferWindowPos(
                hdwp,
                *h,
                None,
                want.left - dl,
                want.top - dt,
                (want.right - want.left) + dl + dr,
                (want.bottom - want.top) + dt + db,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )?;
        }
        EndDeferWindowPos(hdwp)?;
    }
    Ok(t.elapsed().as_secs_f64() * 1000.0)
}

fn rect_json(r: RECT) -> String {
    format!("[{},{},{},{}]", r.left, r.top, r.right, r.bottom)
}

fn main() -> Result<()> {
    if std::env::args().any(|a| a == "--client") {
        return client();
    }
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    *START.lock().unwrap() = Some(Instant::now());
    let hook = unsafe {
        SetWinEventHook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)
    };
    if hook.is_invalid() {
        return Err(Error::from_thread());
    }

    // Lancement des fenêtres de test.
    let exe = std::env::current_exe().expect("exe");
    let t_launch = now_ms();
    let mut client = std::process::Command::new(&exe).arg("--client").spawn().expect("client");
    let charmap = std::process::Command::new("charmap.exe").spawn().ok();
    let mut pids = vec![client.id()];
    if let Some(c) = &charmap {
        pids.push(c.id());
    }
    pump(Duration::from_millis(2500));

    let wins = discover(&pids);
    let created: HashMap<isize, f64> = EVENTS
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.0 == EVENT_OBJECT_SHOW)
        .map(|e| (e.1, e.2 - t_launch))
        .collect();

    // Sauvegarde pour la remise en état.
    // Seules les fenêtres gérées sont déplacées, donc seules elles sont sauvegardées et vérifiées.
    let saved: Vec<(HWND, WINDOWPLACEMENT)> = wins
        .iter()
        .filter(|w| w.managed)
        .map(|w| {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            unsafe {
                let _ = GetWindowPlacement(w.hwnd, &mut p);
            }
            (w.hwnd, p)
        })
        .collect();

    // Zone de travail de l'écran principal, cadre 6 DIP + écart 8 DIP (jetons DS-01).
    let mon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(mon, &mut mi).ok()? };
    let (mut dx, mut dy) = (0, 0);
    unsafe { GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy)? };
    let k = dx as f32 / 96.0;
    let margin = ((6.0 + 8.0) * k).round() as i32;
    let gap = (8.0 * k).round() as i32;
    let area = RECT { left: mi.rcWork.left + margin, top: mi.rcWork.top + margin, right: mi.rcWork.right - margin, bottom: mi.rcWork.bottom - margin };

    let managed: Vec<&Win> = wins.iter().filter(|w| w.managed).collect();
    let mut tree: Option<Node> = None;
    for i in 0..managed.len() {
        let (w, h) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        tree = Some(match tree {
            None => Node::Leaf(i),
            Some(t) => insert(t, i, w, h),
        });
    }
    let mut rects = HashMap::new();
    if let Some(t) = &tree {
        layout(t, area, gap, &mut rects);
    }
    let targets: Vec<(HWND, RECT)> = managed.iter().enumerate().map(|(i, w)| (w.hwnd, rects[&i])).collect();
    EVENTS.lock().unwrap().clear();
    let place_ms = place(&targets)?;
    pump(Duration::from_millis(600));
    let location_events = EVENTS.lock().unwrap().iter().filter(|e| e.0 == EVENT_OBJECT_LOCATIONCHANGE).count();

    // Arrondis : DWM accepte-t-il la préférence sur une fenêtre d'un autre processus ?
    let corner = |h: HWND| unsafe {
        let pref = DWMWCP_ROUND;
        DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &pref as *const _ as *const _, 4)
            .map(|_| "accepté".to_string())
            .unwrap_or_else(|e| format!("refusé : {}", e.message()))
    };

    let mut out = Vec::new();
    for w in &wins {
        let got = visible_rect(w.hwnd);
        let want = targets.iter().find(|t| t.0 == w.hwnd).map(|t| t.1);
        let fit = want.map(|r| {
            (got.left - r.left).abs() <= 1 && (got.top - r.top).abs() <= 1 && (got.right - r.right).abs() <= 1 && (got.bottom - r.bottom).abs() <= 1
        });
        out.push(format!(
            "{{\"title\":{:?},\"class\":{:?},\"pid\":{},\"managed\":{},\"reason\":{:?},\"show_event_after_launch_ms\":{},\"target\":{},\"actual\":{},\"placed_exactly\":{},\"corner_preference\":{:?}}}",
            w.title,
            w.class,
            w.pid,
            w.managed,
            w.reason,
            created.get(&(w.hwnd.0 as isize)).map(|t| format!("{t:.1}")).unwrap_or("null".into()),
            want.map(rect_json).unwrap_or("null".into()),
            rect_json(got),
            fit.map(|b| b.to_string()).unwrap_or("null".into()),
            corner(w.hwnd)
        ));
    }

    // Remise en état : placements d'origine, puis fermeture de ce qui a été ouvert.
    for (h, p) in &saved {
        unsafe {
            let _ = SetWindowPlacement(*h, p);
        }
    }
    pump(Duration::from_millis(300));
    let restore_detail: Vec<String> = saved
        .iter()
        .map(|(h, p)| {
            let mut now = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            unsafe {
                let _ = GetWindowPlacement(*h, &mut now);
            }
            format!("{{\"title\":{:?},\"before\":{},\"after\":{}}}", text(*h).0, rect_json(p.rcNormalPosition), rect_json(now.rcNormalPosition))
        })
        .collect();
    let restored = saved.iter().all(|(h, p)| {
        let mut now = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        unsafe {
            let _ = GetWindowPlacement(*h, &mut now);
        }
        now.rcNormalPosition == p.rcNormalPosition
    });
    for w in &wins {
        unsafe {
            let _ = PostMessageW(Some(w.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    pump(Duration::from_millis(500));
    if let Some(mut c) = charmap {
        let _ = c.kill();
    }
    let _ = client.kill();
    unsafe {
        let _ = UnhookWinEvent(hook);
    }
    println!(
        "{{\"work_area\":{},\"tiling_area\":{},\"scale\":{},\"windows\":[{}],\"place_batch_ms\":{:.2},\"location_events_after_place\":{},\"restored_original_placements\":{},\"restore_detail\":[{}]}}",
        rect_json(mi.rcWork),
        rect_json(area),
        k,
        out.join(","),
        place_ms,
        location_events,
        restored,
        restore_detail.join(",")
    );
    Ok(())
}
