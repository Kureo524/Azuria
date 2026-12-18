// Scène de référence S1-b, implémentation Slint. Voir ../../README.md (SCENE_REFERENCE).
//
//   s1b-slint.exe                       scène interactive : Ctrl+Alt+Espace ouvre ou ferme le launcher
//   s1b-slint.exe --translucent         variante translucide (M02), sans flou
//   s1b-slint.exe --bench sortie.json   rejoue le scénario du banc, écrit les mesures, puis quitte
//   s1b-slint.exe --pose satellite      état figé pour une capture
#![windows_subsystem = "windows"]

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1b_common::windows::Win32::Foundation::*;
use s1b_common::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use s1b_common::windows::Win32::UI::Input::KeyboardAndMouse::*;
use s1b_common::windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use s1b_common::windows::Win32::UI::WindowsAndMessaging::*;
use s1b_common::windows::core::w;
use s1b_common::{bench, catalog::Catalog, frame, monitors, spring::Spring};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

slint::include_modules!();

const SHARED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../shared");
const PAD: f32 = 12.0;
const F: f32 = 12.0;
const ROW: f32 = 52.0;

struct State {
    catalog: Catalog,
    icons: HashMap<String, slint::Image>,
    rows: Rc<VecModel<Row>>,
    filtered: Vec<usize>,
    is_open: bool,
    sat_index: i32,
    open: Spring,
    height: Spring,
    sat: Spring,
    last_tick: Option<Instant>,
    monitors: Vec<monitors::Monitor>,
    refresh_hz: u32,
    bench: bool,
    recorder: bench::Recorder,
    notifier: bool,
}

static NOTIFIER_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    static HOTKEY: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    static DEACTIVATE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    static STEP: slint::Timer = slint::Timer::default();
    static STATE: RefCell<Option<Rc<RefCell<State>>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn subclass_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_ACTIVATE && (wp.0 & 0xffff) as u32 == WA_INACTIVE {
        let _ = slint::invoke_from_event_loop(|| DEACTIVATE.with(|d| if let Some(f) = &*d.borrow() { f() }));
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

fn hwnd_of(ui: &Launcher) -> Option<HWND> {
    match ui.window().window_handle().window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
        _ => None,
    }
}

fn panel_h(rows: usize) -> f32 {
    let n = rows.clamp(1, 5) as f32;
    PAD + 24.0 + n * ROW + (n - 1.0) * 4.0 + 8.0 + 1.0 + 52.0 + PAD
}

fn refilter(ui: &Launcher, st: &mut State) {
    st.filtered = st.catalog.filter(&ui.get_query());
    let rows: Vec<Row> = st
        .filtered
        .iter()
        .map(|&i| {
            let e = &st.catalog.entries[i];
            Row {
                name: e.name.clone().into(),
                description: e.description.clone().into(),
                icon: st.icons.get(&e.icon).cloned().unwrap_or_default(),
            }
        })
        .collect();
    st.rows.set_vec(rows);
    ui.set_current(0);
    st.sat_index = -1;
    st.sat.target = 0.0;
    st.height.target = panel_h(st.filtered.len());
    ui.set_list_scroll(0.0);
    if ui.window().is_visible() {
        update_mask(ui, st);
    }
}

/// Avance les ressorts d'une image et pousse les valeurs dans l'interface ; demande une image tant que ça bouge.
fn tick(ui: &Launcher, st: &mut State) {
    let now = Instant::now();
    let dt = st.last_tick.map(|t| (now - t).as_secs_f32()).unwrap_or(1.0 / 144.0);
    st.last_tick = Some(now);
    st.open.step(dt);
    st.height.step(dt);
    st.sat.step(dt);
    ui.set_open_value(st.open.value);
    ui.set_height_value(st.height.value);
    ui.set_sat_value(st.sat.value);
    ui.set_sat_index(st.sat_index);
    let moving = st.open.moving() || st.height.moving() || st.sat.moving();
    if moving {
        // Pas suivant par un minuteur de 4 ms, actif seulement pendant le mouvement. (Chaîner les pas sur le
        // rendu perd des images avec le moteur Skia : constaté.) Slint regroupe les changements par image.
        let ui_weak = ui.as_weak();
        STEP.with(|t| {
            if !t.running() {
                t.start(slint::TimerMode::Repeated, Duration::from_millis(4), move || {
                    if let Some(ui) = ui_weak.upgrade() {
                        STATE.with(|s| {
                            if let Some(st) = &*s.borrow()
                                && let Ok(mut st) = st.try_borrow_mut() {
                                    tick(&ui, &mut st);
                                }
                        });
                    }
                });
            }
        });
    } else {
        STEP.with(|t| t.stop());
        st.last_tick = None;
        if ui.window().is_visible() {
            update_mask(ui, st); // retire aussi la zone d'un satellite fermé
        }
        if !st.is_open && st.open.value == 0.0 && ui.window().is_visible() {
            let _ = ui.hide();
            ui.set_query(SharedString::new());
            refilter(ui, st);
        }
    }
}

fn update_mask(ui: &Launcher, st: &State) {
    let Some(hwnd) = hwnd_of(ui) else { return };
    let k = ui.window().scale_factor();
    let h = ui.get_win_h();
    let max_h = ui.get_max_panel_h();
    let t = ui.get_t();
    let r = |x: f32, y: f32, w: f32, h: f32| RECT {
        left: (x * k).floor() as i32,
        top: (y * k).floor() as i32,
        right: ((x + w) * k).ceil() as i32,
        bottom: ((y + h) * k).ceil() as i32,
    };
    // Hauteur réelle : on grandit tout de suite, on ne rétrécit qu'à l'arrêt (la région découpe aussi le rendu).
    let ph = st.height.target.max(st.height.value).min(max_h);
    let mut rects = vec![r(0.0, h - t - ph, 2.0 * F + 560.0, ph + t)];
    if st.sat_index >= 0 {
        let sh = ui.get_sat_h();
        let cy = ui.get_sat_center_y();
        rects.push(r(2.0 * F + 560.0 + 16.0, cy - sh / 2.0, 220.0, sh));
    }
    let _ = frame::set_region(hwnd, &rects);
}

fn place(ui: &Launcher, st: &mut State) {
    let Some(hwnd) = hwnd_of(ui) else { return };
    let mut p = POINT::default();
    if !st.bench {
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
    }
    let m = monitors::at(&st.monitors, p.x, p.y);
    st.refresh_hz = m.refresh_hz;
    let (w, h) = ((ui.get_win_w() * m.scale).round() as i32, (ui.get_win_h() * m.scale).round() as i32);
    let x = m.rect.left + (m.rect.right - m.rect.left) / 2 - ((F + 280.0) * m.scale).round() as i32;
    let y = m.rect.bottom - h;
    unsafe {
        // Pas de bouton dans la barre des tâches ; placement en pixels physiques.
        let _ = SetWindowSubclass(hwnd, Some(subclass_proc), 1, 0);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_TOOLWINDOW.0 as isize);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

/// Compte les images rendues. À installer après le premier affichage : avant, la fenêtre winit et son moteur de
/// rendu n'existent pas, et le notificateur n'est jamais appelé (constaté).
fn install_notifier(ui: &Launcher) {
    let r = ui.window().set_rendering_notifier(move |state, _| {
        NOTIFIER_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let slint::RenderingState::AfterRendering = state {
            STATE.with(|s| {
                if let Some(st) = &*s.borrow() {
                    if let Ok(mut st) = st.try_borrow_mut() {
                        st.recorder.frame();
                    }
                }
            });
        }
    });
    if let Err(e) = r {
        panic!("notificateur de rendu indisponible : {e:?}");
    }
}

fn open(ui: &Launcher, st: &mut State) {
    if !ui.window().is_visible() {
        let _ = ui.show();
        place(ui, st);
        if !st.notifier {
            install_notifier(ui);
            st.notifier = true;
        }
    }
    st.is_open = true;
    st.open.target = 1.0;
    update_mask(ui, st);
    if !st.bench
        && let Some(h) = hwnd_of(ui) {
            unsafe {
                let _ = SetForegroundWindow(h);
            }
        }
    ui.invoke_focus_search();
    tick(ui, st);
}

fn close(ui: &Launcher, st: &mut State) {
    st.is_open = false;
    st.sat_index = -1;
    st.sat.target = 0.0;
    st.open.target = 0.0;
    tick(ui, st);
}

fn open_sat(ui: &Launcher, st: &mut State, index: i32, x: f32, y: f32) {
    if index < 0 || index as usize >= st.filtered.len() {
        return;
    }
    let e = &st.catalog.entries[st.filtered[index as usize]];
    ui.set_sat_row(Row {
        name: e.name.clone().into(),
        description: e.description.clone().into(),
        icon: st.icons.get(&e.icon).cloned().unwrap_or_default(),
    });
    ui.set_current(index);
    ui.set_sat_origin_x(x);
    ui.set_sat_origin_y(y);
    st.sat_index = index;
    st.sat.target = 1.0;
    ui.set_sat_index(index);
    update_mask(ui, st);
    tick(ui, st);
}

fn open_sat_current(ui: &Launcher, st: &mut State) {
    let i = ui.get_current();
    // Position des points de l'entrée courante (même géométrie que scene.slint, défilement compris).
    let top = ui.get_win_h() - ui.get_t() - st.height.value * st.open.value;
    let x = F + 560.0 - PAD - 8.0 - 16.0;
    let y = top + PAD + 24.0 + i as f32 * (ROW + 4.0) + ROW / 2.0 + ui.get_list_scroll();
    open_sat(ui, st, i, x, y);
}

/// Déplace la sélection et garde l'entrée visible dans la liste (défilement).
fn move_selection(ui: &Launcher, st: &mut State, d: i32) {
    let n = st.filtered.len() as i32;
    if n == 0 {
        return;
    }
    let i = (ui.get_current() + d).clamp(0, n - 1);
    ui.set_current(i);
    let top = i as f32 * (ROW + 4.0);
    let view = ui.get_list_h();
    let scroll = -ui.get_list_scroll(); // viewport-y est négatif quand on descend
    if top < scroll {
        ui.set_list_scroll(-top);
    } else if top + ROW > scroll + view {
        ui.set_list_scroll(-(top + ROW - view));
    }
}

fn close_sat(ui: &Launcher, st: &mut State) {
    st.sat_index = -1;
    st.sat.target = 0.0;
    tick(ui, st);
}

fn act(ui: &Launcher, st: &mut State, action: &str) {
    match action {
        "open" => open(ui, st),
        "close" => close(ui, st),
        "down" => move_selection(ui, st, 1),
        "sat" => open_sat_current(ui, st),
        "satclose" => close_sat(ui, st),
        "esc" => {
            if st.sat_index >= 0 {
                close_sat(ui, st)
            } else {
                close(ui, st)
            }
        }
        "clear" => {
            ui.set_query(SharedString::new());
            refilter(ui, st);
            tick(ui, st);
        }
        a if a.starts_with("type:") => {
            ui.set_query(format!("{}{}", ui.get_query(), &a[5..]).into());
            refilter(ui, st);
            tick(ui, st);
        }
        _ => {}
    }
}

fn run_script(ui: slint::Weak<Launcher>, st: Rc<RefCell<State>>, steps: Rc<Vec<(u64, String)>>, i: usize, out: Option<String>) {
    if i >= steps.len() {
        if let Some(path) = out {
            let s = st.borrow();
            let report = s.recorder.report("slint", &format!("1.19.1 {}", std::env::var("S1B_RENDERER").unwrap_or_else(|_| "skia".into())), s.refresh_hz, ui.upgrade().map(|u| u.get_translucent()).unwrap_or(false));
            std::fs::write(&path, report).expect("écriture du rapport");
            let _ = slint::quit_event_loop();
        }
        return;
    }
    let (delay, action) = steps[i].clone();
    slint::Timer::single_shot(Duration::from_millis(delay), move || {
        if let Some(ui) = ui.upgrade() {
            let mark = st.borrow_mut().recorder.action(&action).expect("mesure");
            if !mark {
                act(&ui, &mut st.borrow_mut(), &action);
            }
        }
        run_script(ui, st, steps, i + 1, out);
    });
}

unsafe extern "system" fn hotkey_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_HOTKEY {
        let _ = slint::invoke_from_event_loop(|| HOTKEY.with(|h| if let Some(f) = &*h.borrow() { f() }));
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let translucent = args.iter().any(|a| a == "--translucent");
    let bench_out = arg("--bench");
    let pose = arg("--pose");

    let tokens: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{SHARED}/DESIGN_TOKENS.json"))?)?;
    let mons = monitors::enumerate()?;
    let gpu = frame::Gpu::new()?;
    let _frames = frame::Frames::new(
        &gpu,
        &mons,
        tokens["frame"]["thickness"].as_f64().unwrap_or(6.0) as f32,
        tokens["radius"]["window"].as_f64().unwrap_or(16.0) as f32,
        frame::color(tokens["color"]["surface"]["obsidian"].as_str().unwrap_or("#14181E"), 1.0),
    )?;

    // Moteur Skia : femtovg (OpenGL) ne compose pas l'alpha sous Windows, la transparence y est noire (constaté).
    let renderer = std::env::var("S1B_RENDERER").unwrap_or_else(|_| "skia".into());
    slint::BackendSelector::new().renderer_name(renderer).select()?;
    let ui = Launcher::new()?;
    ui.set_translucent(translucent);
    let catalog = Catalog::load(&format!("{SHARED}/catalog.json"))?;
    let mut icons = HashMap::new();
    for name in &catalog.icons {
        icons.insert(name.clone(), slint::Image::load_from_path(std::path::Path::new(&format!("{SHARED}/icons/{name}.png")))?);
    }
    let rows = Rc::new(VecModel::<Row>::default());
    ui.set_results(ModelRc::from(rows.clone()));
    let st = Rc::new(RefCell::new(State {
        catalog,
        icons,
        rows,
        filtered: Vec::new(),
        is_open: false,
        sat_index: -1,
        open: Spring::new(0.0, 0.0005),
        height: Spring::new(panel_h(4), 0.05),
        sat: Spring::new(0.0, 0.0005),
        last_tick: None,
        refresh_hz: mons[0].refresh_hz,
        monitors: mons,
        bench: bench_out.is_some() || pose.is_some(),
        recorder: bench::Recorder::new(),
        notifier: false,
    }));
    STATE.with(|s| *s.borrow_mut() = Some(st.clone()));
    refilter(&ui, &mut st.borrow_mut());
    {
        let s = st.borrow();
        ui.set_height_value(s.height.value);
    }

    macro_rules! on {
        ($setter:ident, |$ui:ident, $s:ident $(, $p:ident : $t:ty)*| $body:expr) => {{
            let (w, st) = (ui.as_weak(), st.clone());
            ui.$setter(move |$($p: $t),*| {
                if let Some($ui) = w.upgrade() {
                    let $s = &mut *st.borrow_mut();
                    $body
                }
            });
        }};
    }
    on!(on_query_edited, |ui, s, _q: SharedString| { refilter(&ui, s); tick(&ui, s) });
    on!(on_move_selection, |ui, s, d: i32| move_selection(&ui, s, d));
    on!(on_open_sat, |ui, s, i: i32, x: f32, y: f32| open_sat(&ui, s, i, x, y));
    on!(on_open_sat_current, |ui, s| open_sat_current(&ui, s));
    on!(on_escape_pressed, |ui, s| act(&ui, s, "esc"));
    on!(on_activate_current, |ui, s| close(&ui, s));

    // Fermeture au clic extérieur : Slint n'expose pas la perte d'activation de la fenêtre ; on sous-classe le HWND
    // (WM_ACTIVATE) au premier affichage, dans `place`.
    {
        let (w, st) = (ui.as_weak(), st.clone());
        DEACTIVATE.with(|d| {
            *d.borrow_mut() = Some(Box::new(move || {
                if let Some(ui) = w.upgrade() {
                    // Ce rappel peut arriver pendant un appel Win32 qui tient déjà l'état : on n'y entre pas alors.
                    let Ok(mut guard) = st.try_borrow_mut() else { return };
                    let s = &mut *guard;
                    if s.is_open && !s.bench {
                        close(&ui, s)
                    }
                }
            }))
        });
    }

    // Raccourci global Ctrl+Alt+Espace, reçu par une fenêtre message.
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(hotkey_proc),
            hInstance: GetModuleHandleW(None)?.into(),
            lpszClassName: w!("AzuriaS1bHotkey"),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let msg_hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("AzuriaS1bHotkey"), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)?;
        RegisterHotKey(Some(msg_hwnd), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32)?;
    }
    {
        let (w, st) = (ui.as_weak(), st.clone());
        HOTKEY.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                if let Some(ui) = w.upgrade() {
                    let s = &mut *st.borrow_mut();
                    if s.is_open { close(&ui, s) } else { open(&ui, s) }
                }
            }))
        });
    }

    if let Some(out) = bench_out {
        run_script(ui.as_weak(), st.clone(), Rc::new(bench::scenario()), 0, Some(out));
    } else if let Some(p) = pose {
        run_script(ui.as_weak(), st.clone(), Rc::new(bench::pose(&p)), 0, None);
        if let Ok(path) = std::env::var("S1B_DEBUG") {
            slint::Timer::single_shot(Duration::from_secs(4), move || {
                let _ = std::fs::write(&path, format!("notifier_calls={}", NOTIFIER_CALLS.load(std::sync::atomic::Ordering::Relaxed)));
            });
        }
    }
    slint::run_event_loop_until_quit()?;
    Ok(())
}
