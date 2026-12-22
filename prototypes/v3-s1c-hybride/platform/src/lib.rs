//! Adaptateur Windows du spike S1-c : cadre, raccourci global, placement, ressources. Aucun lien avec Qt.
//! Le cadre et le raccourci vivent dans un fil à eux, avec sa boucle de messages ; les événements sortent par un rappel.

#![warn(clippy::undocumented_unsafe_blocks)]

use std::sync::mpsc;
use std::thread::JoinHandle;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub use s1b_common::bench::{Recorder, pose, scenario};
pub use s1b_common::metrics::memory_mib;
pub use s1b_common::monitors::{Monitor, enumerate};
use s1b_common::{frame, monitors};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Toggle,
    Quit,
}

const TOGGLE: i32 = 1;
const QUIT: i32 = 2;

pub struct Platform {
    /// Événement Windows qui demande l'arrêt du fil.
    stop: HANDLE,
    thread: Option<JoinHandle<()>>,
    pub monitors: Vec<Monitor>,
}

pub struct FrameStyle {
    pub thickness: f32,
    pub inner_radius: f32,
    pub fill: String,
}

impl Platform {
    /// Ctrl+Alt+Espace : ouvrir ou fermer. Ctrl+Alt+F12 : quitter. Ni crochet, ni injection.
    pub fn start(style: FrameStyle, on_event: impl Fn(Event) + Send + 'static) -> Result<Self> {
        // Avant de créer le fil : une erreur ici ne laisse rien derrière elle. Un HMONITOR ne passe pas d'un fil à
        // l'autre (le compilateur le refuse), chaque fil énumère donc les siens.
        let monitors = monitors::enumerate()?;
        let (ready, started) = mpsc::channel();
        // SAFETY: création sans nom ; le handle est fermé dans `drop`, après la fin du fil.
        let stop = unsafe { CreateEventW(None, true, false, None)? };
        let stop_raw = stop.0 as isize; // un HANDLE ne passe pas d'un fil à l'autre, sa valeur si
        let thread = std::thread::spawn(move || {
            let setup = || -> Result<_> {
                let monitors = monitors::enumerate()?;
                let gpu = frame::Gpu::new()?;
                let fill = frame::color(&style.fill, 1.0);
                let frames = frame::Frames::new(&gpu, &monitors, style.thickness, style.inner_radius, fill)?;
                Ok((gpu, frames))
            };
            let (_gpu, _frames) = match setup() {
                Ok(kept) => {
                    let _ = ready.send(Ok(()));
                    kept
                }
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            // SAFETY: raccourcis et messages appartiennent à ce fil ; `msg` vit pendant toute la boucle.
            unsafe {
                for (id, key) in [(TOGGLE, VK_SPACE), (QUIT, VK_F12)] {
                    if let Err(e) = RegisterHotKey(None, id, mods, key.0 as u32) {
                        eprintln!("raccourci {id} indisponible : {e}");
                    }
                }
                let stop = HANDLE(stop_raw as _);
                let mut msg = MSG::default();
                while MsgWaitForMultipleObjects(Some(&[stop]), false, INFINITE, QS_ALLINPUT) != WAIT_OBJECT_0 {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        match (msg.message, msg.wParam.0 as i32) {
                            (WM_HOTKEY, TOGGLE) => on_event(Event::Toggle),
                            (WM_HOTKEY, QUIT) => on_event(Event::Quit),
                            _ => {
                                DispatchMessageW(&msg);
                            }
                        }
                    }
                }
                for id in [TOGGLE, QUIT] {
                    let _ = UnregisterHotKey(None, id);
                }
            }
        });
        let outcome = started.recv().map_err(|_| Error::new(E_FAIL, "fil Windows arrêté")).and_then(|r| r);
        // Construit d'abord : en cas d'échec, `drop` rejoint le fil et ferme l'événement.
        let platform = Self { stop, thread: Some(thread), monitors };
        outcome.map(|()| platform)
    }
}

impl Drop for Platform {
    fn drop(&mut self) {
        // SAFETY: événement créé par `start`, encore ouvert ; fermé une seule fois, quand plus personne ne l'attend.
        unsafe {
            let _ = SetEvent(self.stop);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
            let _ = CloseHandle(self.stop);
        }
    }
}

/// Place la fenêtre en bas de l'écran du curseur (ou de l'écran principal), `anchor_x` (DIP) au centre de l'écran.
/// En pixels physiques : les coordonnées logiques de Qt sont fausses quand les échelles diffèrent.
pub fn place_bottom(hwnd: isize, size: (i32, i32), anchor_x: f64, monitors: &[Monitor], primary: bool) -> Result<u32> {
    let mut p = POINT::default();
    if !primary {
        // SAFETY: `p` est valide.
        unsafe { GetCursorPos(&mut p)? };
    }
    let m = monitors::at(monitors, p.x, p.y);
    let px = |dip: f64| (dip * m.scale as f64).round() as i32;
    let (w, h) = (px(size.0 as f64), px(size.1 as f64));
    let x = m.rect.left + (m.rect.right - m.rect.left) / 2 - px(anchor_x);
    // SAFETY: un HWND périmé donne une erreur, pas un comportement indéfini.
    unsafe { SetWindowPos(HWND(hwnd as _), Some(HWND_TOPMOST), x, m.rect.bottom - h, w, h, SWP_NOACTIVATE)? };
    Ok(m.refresh_hz)
}

pub fn bring_to_front(hwnd: isize) {
    // SAFETY: idem ; un refus de Windows est sans conséquence.
    let _ = unsafe { SetForegroundWindow(HWND(hwnd as _)) };
}

#[derive(Clone, Copy, Debug)]
pub struct Resources {
    pub handles: u32,
    pub gdi: u32,
    pub user: u32,
    pub threads: u32,
    pub private_mib: f64,
}

pub fn resources() -> Result<Resources> {
    // SAFETY: pseudo-handle du processus courant ; structures locales à la taille déclarée ; instantané refermé.
    unsafe {
        let me = GetCurrentProcess();
        let mut handles = 0;
        GetProcessHandleCount(me, &mut handles)?;
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;
        let mut entry = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut threads = 0;
        let mut next = Thread32First(snapshot, &mut entry);
        while next.is_ok() {
            threads += (entry.th32OwnerProcessID == GetCurrentProcessId()) as u32;
            next = Thread32Next(snapshot, &mut entry);
        }
        CloseHandle(snapshot)?;
        Ok(Resources {
            handles,
            gdi: GetGuiResources(me, GR_GDIOBJECTS),
            user: GetGuiResources(me, GR_USEROBJECTS),
            threads,
            private_mib: memory_mib()?.0,
        })
    }
}
