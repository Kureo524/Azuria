//! Spike S4 (M0) : Overview avec glisser de fichier maintenu (spec WINDOW_MANAGEMENT, « cas essentiel »).
//!
//! Scénario : un fichier est en cours de glisser (OLE, bouton maintenu) ; un raccourci ouvre l'Overview ; le survol
//! d'une miniature pendant 400 ms active la fenêtre cible et ferme l'Overview ; le glisser continue et le fichier est
//! déposé dans l'application cible, qui était entièrement cachée derrière une autre fenêtre.
//!
//! L'Overview ne lit jamais le contenu du glisser, n'accepte jamais le dépôt (DROPEFFECT_NONE) et ne synthétise
//! aucun relâchement. Seul le **banc** (`--auto`) simule la main de l'utilisateur avec SendInput, pour rejouer le
//! scénario sans intervention ; il déplace donc le vrai curseur pendant quelques secondes.
//!
//!   s4-overview.exe --auto            banc automatique, JSON sur la sortie standard
//!   s4-overview.exe --manual          Overview seul, sur toutes les fenêtres : Ctrl+Alt+O, à essayer avec l'Explorateur
//! Modes internes : --overview <journal> [pids], --source <fichier>, --target <journal>.

use std::cell::RefCell;
use std::io::Write;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

fn log(path: &str, line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

fn register_class(name: PCWSTR, proc_: WNDPROC, brush: HBRUSH) {
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: proc_,
            hInstance: GetModuleHandleW(None).unwrap().into(),
            lpszClassName: name,
            hbrBackground: brush,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

fn message_loop() {
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn plain_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_DESTROY {
            PostQuitMessage(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}

// --- Source : démarre un vrai glisser OLE d'un fichier (objet de données du Shell) ------------------------------

#[implement(IDropSource)]
struct Source;
impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, esc: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if esc.as_bool() {
            DRAGDROP_S_CANCEL
        } else if (keys.0 & MK_LBUTTON.0) == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }
    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

thread_local! {
    static SOURCE_FILE: RefCell<String> = const { RefCell::new(String::new()) };
    static TARGET_LOG: RefCell<String> = const { RefCell::new(String::new()) };
}

unsafe extern "system" fn source_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_LBUTTONDOWN {
            let path = SOURCE_FILE.with(|f| f.borrow().clone());
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None) {
                if let Ok(data) = item.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) {
                    let src: IDropSource = Source.into();
                    let mut effect = DROPEFFECT_NONE;
                    let _ = DoDragDrop(&data, &src, DROPEFFECT_COPY, &mut effect);
                }
            }
            return LRESULT(0);
        }
        plain_proc(h, m, w, l)
    }
}

fn source(file: &str, cover_rect: (i32, i32, i32, i32)) {
    unsafe {
        let _ = OleInitialize(None);
        SOURCE_FILE.with(|f| *f.borrow_mut() = file.to_string());
        register_class(w!("S4Source"), Some(source_proc), HBRUSH(GetStockObject(DKGRAY_BRUSH).0));
        register_class(w!("S4Cover"), Some(plain_proc), HBRUSH(GetStockObject(GRAY_BRUSH).0));
        let inst = GetModuleHandleW(None).unwrap();
        let _ = CreateWindowExW(WINDOW_EX_STYLE(0), w!("S4Source"), w!("S4 Source"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 400, 300, None, None, Some(inst.into()), None);
        // Fenêtre qui cache entièrement la cible : sans l'Overview, le dépôt est impossible.
        let (x, y, w, hh) = cover_rect;
        let _ = CreateWindowExW(WINDOW_EX_STYLE(0), w!("S4Cover"), w!("S4 Cache"), WS_POPUP | WS_VISIBLE, x, y, w, hh, None, None, Some(inst.into()), None);
        message_loop();
    }
}

/// Fenêtre qui cache la cible, seule : la source est alors le vrai Explorateur (`demo-explorateur.ps1`).
fn cover((x, y, w, hh): (i32, i32, i32, i32)) {
    unsafe {
        register_class(w!("S4Cover"), Some(plain_proc), HBRUSH(GetStockObject(GRAY_BRUSH).0));
        let inst = GetModuleHandleW(None).unwrap();
        let _ = CreateWindowExW(WINDOW_EX_STYLE(0), w!("S4Cover"), w!("S4 Cache"), WS_POPUP | WS_VISIBLE, x, y, w, hh, None, None, Some(inst.into()), None);
        message_loop();
    }
}

// --- Cible : une application qui accepte les fichiers déposés ----------------------------------------------------

#[implement(IDropTarget)]
struct Target;
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, _: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { *effect = DROPEFFECT_COPY };
        TARGET_LOG.with(|l| log(&l.borrow(), "target:dragenter"));
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { *effect = DROPEFFECT_COPY };
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        Ok(())
    }
    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *effect = DROPEFFECT_COPY;
            let fmt = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
            let mut name = String::from("?");
            if let Some(d) = data.as_ref() {
                if let Ok(mut medium) = d.GetData(&fmt) {
                    let hdrop = HDROP(medium.u.hGlobal.0);
                    let mut buf = [0u16; 520];
                    let n = DragQueryFileW(hdrop, 0, Some(&mut buf));
                    name = String::from_utf16_lossy(&buf[..n as usize]);
                    ReleaseStgMedium(&mut medium);
                }
            }
            // Seulement le nom du fichier : le chemin contient le nom de l'utilisateur.
            let base = name.rsplit(['\\', '/']).next().unwrap_or("?");
            TARGET_LOG.with(|l| log(&l.borrow(), &format!("target:drop {base}")));
        }
        Ok(())
    }
}

unsafe extern "system" fn target_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_ACTIVATE && (w.0 & 0xffff) as u32 != WA_INACTIVE {
        TARGET_LOG.with(|lg| log(&lg.borrow(), "target:activated"));
    }
    unsafe { plain_proc(h, m, w, l) }
}

fn target(logpath: &str, rect: (i32, i32, i32, i32)) {
    unsafe {
        let _ = OleInitialize(None);
        TARGET_LOG.with(|l| *l.borrow_mut() = logpath.to_string());
        register_class(w!("S4Target"), Some(target_proc), HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let (x, y, w, hh) = rect;
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("S4Target"), w!("S4 Cible"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, x, y, w, hh, None, None, Some(GetModuleHandleW(None).unwrap().into()), None).unwrap();
        let t: IDropTarget = Target.into();
        RegisterDragDrop(hwnd, &t).unwrap();
        message_loop();
    }
}

// --- Overview : miniatures DWM, activation au survol pendant un glisser --------------------------------------------

struct Thumb {
    src: HWND,
    id: isize,
    rect: RECT, // écran
    title: String,
}

struct Ov {
    hwnd: HWND,
    log: String,
    pids: Vec<u32>,
    thumbs: Vec<Thumb>,
    hovered: Option<(usize, Instant)>,
    /// Miniature sous le curseur à l'ouverture : ignorée tant que le pointeur n'en est pas sorti (sinon une pause
    /// active la fenêtre d'où part le glisser — constaté au premier essai).
    armed_after_leave: Option<usize>,
    opened_at: Option<Instant>,
}

thread_local! {
    static OV: RefCell<Option<Ov>> = const { RefCell::new(None) };
}

fn ov<R>(f: impl FnOnce(&mut Ov) -> R) -> Option<R> {
    OV.with(|o| o.try_borrow_mut().ok().and_then(|mut o| o.as_mut().map(f)))
}

fn candidates(pids: &[u32], own: HWND) -> Vec<(HWND, String)> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut all as *mut _ as isize));
    }
    all.into_iter()
        .filter(|h| *h != own)
        .filter_map(|h| unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if !pids.is_empty() && !pids.contains(&pid) {
                return None;
            }
            let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
            // Les fenêtres réduites restent proposées (spec) ; leur miniature DWM est à vérifier.
            if !IsWindowVisible(h).as_bool() || cloaked != 0 || ex.contains(WS_EX_TOOLWINDOW) {
                return None;
            }
            let mut t = [0u16; 256];
            let n = GetWindowTextW(h, &mut t);
            if n == 0 {
                return None;
            }
            Some((h, String::from_utf16_lossy(&t[..n as usize])))
        })
        .collect()
}

fn open_overview(o: &mut Ov) {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let r = mi.rcMonitor;
        let _ = SetWindowPos(o.hwnd, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        let list = candidates(&o.pids, o.hwnd);
        let n = list.len().max(1) as i32;
        let cols = (n as f32).sqrt().ceil() as i32;
        let rows = (n + cols - 1) / cols;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let pad = w / 20;
        let cw = (w - pad * (cols + 1)) / cols;
        let ch = (h - pad * (rows + 1)) / rows;
        o.thumbs.clear();
        for (i, (src, title)) in list.into_iter().enumerate() {
            let (c, rr) = (i as i32 % cols, i as i32 / cols);
            let cell = RECT { left: pad + c * (cw + pad), top: pad + rr * (ch + pad), right: pad + c * (cw + pad) + cw, bottom: pad + rr * (ch + pad) + ch };
            if let Ok(id) = DwmRegisterThumbnail(o.hwnd, src) {
                // Garder les proportions de la source.
                let size = DwmQueryThumbnailSourceSize(id).unwrap_or_default();
                let (sw, sh) = (size.cx.max(1) as f32, size.cy.max(1) as f32);
                let k = (cw as f32 / sw).min(ch as f32 / sh);
                let (tw, th) = ((sw * k) as i32, (sh * k) as i32);
                let dest = RECT { left: cell.left + (cw - tw) / 2, top: cell.top + (ch - th) / 2, right: cell.left + (cw - tw) / 2 + tw, bottom: cell.top + (ch - th) / 2 + th };
                let props = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                    rcDestination: dest,
                    fVisible: true.into(),
                    opacity: 255,
                    ..Default::default()
                };
                let _ = DwmUpdateThumbnailProperties(id, &props);
                let screen = RECT { left: dest.left + r.left, top: dest.top + r.top, right: dest.right + r.left, bottom: dest.bottom + r.top };
                log(&o.log, &format!("thumb {} {} {} {} {} {}", src.0 as isize, screen.left, screen.top, screen.right, screen.bottom, title));
                o.thumbs.push(Thumb { src, id, rect: screen, title });
            }
        }
        o.opened_at = Some(Instant::now());
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        o.armed_after_leave = o.thumbs.iter().position(|t| p.x >= t.rect.left && p.x < t.rect.right && p.y >= t.rect.top && p.y < t.rect.bottom);
        o.hovered = None;
        log(&o.log, &format!("overview:open thumbs={} under_cursor={:?}", o.thumbs.len(), o.armed_after_leave));
    }
}

fn close_overview(o: &mut Ov) {
    unsafe {
        for t in o.thumbs.drain(..) {
            let _ = DwmUnregisterThumbnail(t.id);
        }
        let _ = ShowWindow(o.hwnd, SW_HIDE);
    }
    o.hovered = None;
    o.opened_at = None;
    log(&o.log, "overview:close");
}

fn hover(o: &mut Ov, x: i32, y: i32) {
    let idx = o.thumbs.iter().position(|t| x >= t.rect.left && x < t.rect.right && y >= t.rect.top && y < t.rect.bottom);
    if let Some(a) = o.armed_after_leave {
        if idx == Some(a) {
            return;
        }
        o.armed_after_leave = None;
    }
    match (idx, o.hovered) {
        (Some(i), Some((j, _))) if i == j => {}
        (Some(i), _) => o.hovered = Some((i, Instant::now())),
        (None, _) => o.hovered = None,
    }
}

fn activate_hovered(o: &mut Ov) {
    if let Some((i, since)) = o.hovered {
        if since.elapsed() >= Duration::from_millis(400) {
            let t = &o.thumbs[i];
            let (src, title) = (t.src, t.title.clone());
            unsafe {
                if IsIconic(src).as_bool() {
                    let _ = ShowWindow(src, SW_RESTORE);
                }
                let ok = SetForegroundWindow(src).as_bool();
                log(&o.log, &format!("overview:activate {title} setforeground={ok}"));
            }
            close_overview(o);
            unsafe {
                log(&o.log, &format!("overview:foreground_is_target={}", GetForegroundWindow() == src));
            }
        }
    }
}

#[implement(IDropTarget)]
struct OvDrop;
impl IDropTarget_Impl for OvDrop_Impl {
    fn DragEnter(&self, _: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { *effect = DROPEFFECT_NONE }; // l'Overview n'accepte jamais le dépôt
        ov(|o| {
            log(&o.log, "overview:dragenter");
            hover(o, pt.x, pt.y)
        });
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { *effect = DROPEFFECT_NONE };
        ov(|o| hover(o, pt.x, pt.y));
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        ov(|o| o.hovered = None);
        Ok(())
    }
    fn Drop(&self, _: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { *effect = DROPEFFECT_NONE };
        ov(|o| log(&o.log, "overview:drop-refused"));
        Ok(())
    }
}

const TIMER_HOVER: usize = 7;

unsafe extern "system" fn overview_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_HOTKEY => {
            ov(|o| {
                log(&o.log, "overview:hotkey");
                if o.opened_at.is_some() { close_overview(o) } else { open_overview(o) }
            });
            return LRESULT(0);
        }
        WM_TIMER if w.0 == TIMER_HOVER => {
            ov(activate_hovered);
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let mut p = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut p);
            }
            ov(|o| hover(o, p.x, p.y));
        }
        WM_LBUTTONUP => {
            // Hors glisser : un clic sur une miniature l'active tout de suite.
            ov(|o| {
                if let Some((i, _)) = o.hovered {
                    o.hovered = Some((i, Instant::now() - Duration::from_secs(1)));
                    activate_hovered(o);
                }
            });
        }
        WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => {
            ov(close_overview);
        }
        _ => {}
    }
    unsafe { plain_proc(h, m, w, l) }
}

fn overview(logpath: &str, pids: Vec<u32>) {
    unsafe {
        let _ = OleInitialize(None);
        register_class(w!("S4Overview"), Some(overview_proc), CreateSolidBrush(COLORREF(0x001E1814)));
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("S4Overview"), w!("S4 Overview"), WS_POPUP, 0, 0, 10, 10, None, None, Some(GetModuleHandleW(None).unwrap().into()), None).unwrap();
        let t: IDropTarget = OvDrop.into();
        RegisterDragDrop(hwnd, &t).unwrap();
        RegisterHotKey(Some(hwnd), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, u32::from(b'O')).unwrap();
        SetTimer(Some(hwnd), TIMER_HOVER, 50, None);
        OV.with(|o| *o.borrow_mut() = Some(Ov { hwnd, log: logpath.to_string(), pids, thumbs: vec![], hovered: None, armed_after_leave: None, opened_at: None }));
        log(logpath, "overview:ready");
        message_loop();
    }
}

// --- Banc automatique ----------------------------------------------------------------------------------------------

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, size_of::<INPUT>() as i32);
    }
}
fn mouse(flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } } }
}
fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } }
}
fn glide(from: (i32, i32), to: (i32, i32), steps: i32, ms: u64) {
    for i in 1..=steps {
        let x = from.0 + (to.0 - from.0) * i / steps;
        let y = from.1 + (to.1 - from.1) * i / steps;
        unsafe {
            let _ = SetCursorPos(x, y);
        }
        send(&[mouse(MOUSEEVENTF_MOVE)]); // un vrai mouvement, pour la boucle de glisser OLE
        std::thread::sleep(Duration::from_millis(ms));
    }
}

fn read_log(p: &str) -> Vec<String> {
    std::fs::read_to_string(p).unwrap_or_default().lines().map(String::from).collect()
}

fn auto() {
    let exe = std::env::current_exe().unwrap();
    let tmp = std::env::temp_dir();
    let file = tmp.join("azuria-s4-fichier.txt");
    std::fs::write(&file, "Azuria S4").unwrap();
    let (ovlog, tlog) = (tmp.join("azuria-s4-overview.log"), tmp.join("azuria-s4-target.log"));
    let _ = std::fs::remove_file(&ovlog);
    let _ = std::fs::remove_file(&tlog);
    let target_rect = (900, 350, 600, 450);
    let mut target = std::process::Command::new(&exe).args(["--target", tlog.to_str().unwrap(), &format!("{},{},{},{}", target_rect.0, target_rect.1, target_rect.2, target_rect.3)]).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(600));
    let mut source = std::process::Command::new(&exe).args(["--source", file.to_str().unwrap(), &format!("{},{},{},{}", target_rect.0 - 20, target_rect.1 - 20, target_rect.2 + 40, target_rect.3 + 40)]).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(600));
    let pids = format!("{},{}", target.id(), source.id());
    let mut overview = std::process::Command::new(&exe).args(["--overview", ovlog.to_str().unwrap(), &pids]).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(1000));

    let t0 = Instant::now();
    let src_pt = (300, 250);
    unsafe {
        let _ = SetCursorPos(src_pt.0, src_pt.1);
    }
    std::thread::sleep(Duration::from_millis(200));
    send(&[mouse(MOUSEEVENTF_LEFTDOWN)]);
    glide(src_pt, (360, 300), 10, 15); // démarre le glisser OLE
    std::thread::sleep(Duration::from_millis(300));
    send(&[key(VK_CONTROL, false), key(VK_MENU, false), key(VIRTUAL_KEY(b'O' as u16), false), key(VIRTUAL_KEY(b'O' as u16), true), key(VK_MENU, true), key(VK_CONTROL, true)]);
    std::thread::sleep(Duration::from_millis(500));
    // Miniature de la cible, publiée par l'Overview dans son journal.
    let thumb = read_log(ovlog.to_str().unwrap()).iter().find(|l| l.starts_with("thumb ") && l.ends_with("S4 Cible")).map(|l| {
        let v: Vec<i32> = l.split(' ').skip(2).take(4).map(|x| x.parse().unwrap_or(0)).collect();
        ((v[0] + v[2]) / 2, (v[1] + v[3]) / 2)
    });
    let mut dropped = false;
    if let Some(tp) = thumb {
        glide((360, 300), tp, 15, 15);
        std::thread::sleep(Duration::from_millis(700)); // > 400 ms de survol
        let center = (target_rect.0 + target_rect.2 / 2, target_rect.1 + target_rect.3 / 2);
        glide(tp, center, 15, 15);
        std::thread::sleep(Duration::from_millis(300));
    }
    send(&[mouse(MOUSEEVENTF_LEFTUP)]);
    std::thread::sleep(Duration::from_millis(800));
    let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let tl = read_log(tlog.to_str().unwrap());
    if tl.iter().any(|l| l.starts_with("target:drop")) {
        dropped = true;
    }
    let ol = read_log(ovlog.to_str().unwrap());
    for p in [&mut overview, &mut source, &mut target] {
        let _ = p.kill();
    }
    let _ = std::fs::remove_file(&file);
    let q = |v: &Vec<String>| v.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join(",");
    println!(
        "{{\"thumbnail_found\":{},\"file_dropped_in_hidden_target\":{dropped},\"scenario_ms\":{total_ms:.0},\"overview_log\":[{}],\"target_log\":[{}]}}",
        thumb.is_some(),
        q(&ol),
        q(&tl)
    );
}

fn rect_arg(s: &str) -> (i32, i32, i32, i32) {
    let v: Vec<i32> = s.split(',').map(|x| x.parse().unwrap()).collect();
    (v[0], v[1], v[2], v[3])
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("--source") => source(&a[2], rect_arg(&a[3])),
        Some("--target") => target(&a[2], rect_arg(&a[3])),
        Some("--cover") => cover(rect_arg(&a[2])),
        Some("--overview") => overview(&a[2], a.get(3).map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default()),
        Some("--manual") => overview(std::env::temp_dir().join("azuria-s4-manuel.log").to_str().unwrap(), vec![]),
        _ => auto(),
    }
}
