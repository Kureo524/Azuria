//! Ce que la scène demande à Windows : placement, masque de clics, premier plan. Et le banc, piloté depuis Rust.

use crate::guard::guard;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QRectF, QRegion, QString, QVariant};
use s1c_platform::{Monitor, Recorder};
use std::sync::{Mutex, MutexGuard, mpsc};
use std::time::Duration;

#[cxx_qt::bridge]
pub mod qobject {
    // SAFETY: signatures vérifiées par le compilateur C++ ; `winId`, `width` et `height` n'ont pas de précondition, et
    // `WId` est un entier de la taille d'un pointeur.
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qregion.h");
        type QRegion = cxx_qt_lib::QRegion;
        include!(<QtGui/QWindow>);
        type QWindow;
        include!(<QtQuick/QQuickItem>);
        type QQuickItem = crate::shim::ffi::QQuickItem;
        #[rust_name = "win_id"]
        fn winId(self: &QWindow) -> usize;
        fn width(self: &QWindow) -> i32;
        fn height(self: &QWindow) -> i32;
        #[rust_name = "set_mask"]
        fn setMask(self: Pin<&mut QWindow>, region: &QRegion);
        #[rust_name = "request_activate"]
        fn requestActivate(self: Pin<&mut QWindow>);
    }

    extern "RustQt" {
        #[qobject]
        #[qproperty(bool, translucent, READ, CONSTANT)]
        #[qproperty(QString, icon_base, cxx_name = "iconBase", READ, CONSTANT)]
        #[qproperty(bool, bench_running, cxx_name = "benchRunning", READ, NOTIFY)]
        type ShellBridge = super::ShellBridgeRust;

        /// # Safety
        /// `window` vient du QML : fenêtre vivante, ou nulle.
        #[qinvokable]
        #[cxx_name = "setMask"]
        unsafe fn set_mask(self: &ShellBridge, window: *mut QWindow, rects: &QList_QVariant);
        /// # Safety
        /// `window` vient du QML : fenêtre vivante, ou nulle.
        #[qinvokable]
        #[cxx_name = "placeLauncher"]
        unsafe fn place_launcher(self: Pin<&mut ShellBridge>, window: *mut QWindow, anchor_x: f64);
        /// # Safety
        /// `window` vient du QML : fenêtre vivante, ou nulle.
        #[qinvokable]
        unsafe fn activate(self: &ShellBridge, window: *mut QWindow);

        /// # Safety
        /// `rows` vient du QML : élément vivant, ou nul.
        #[qinvokable]
        #[cxx_name = "orderByIndex"]
        unsafe fn order_by_index(self: &ShellBridge, rows: *mut QQuickItem);

        #[qsignal]
        #[cxx_name = "toggleRequested"]
        fn toggle_requested(self: Pin<&mut ShellBridge>);
        #[qsignal]
        #[cxx_name = "benchAction"]
        fn bench_action(self: Pin<&mut ShellBridge>, action: &QString);
    }

    impl cxx_qt::Threading for ShellBridge {}
    impl UniquePtr<ShellBridge> {}

    #[namespace = "rust::cxxqtlib1"]
    // SAFETY: `make_unique` rend un objet neuf, possédé par l'appelant.
    unsafe extern "C++" {
        include!("cxx-qt-lib/common.h");
        #[rust_name = "new_shell_bridge"]
        fn make_unique() -> UniquePtr<ShellBridge>;
    }
}

#[derive(Default)]
pub struct ShellBridgeRust {
    translucent: bool,
    icon_base: QString,
    bench_running: bool,
    monitors: Vec<Monitor>,
    refresh_hz: u32,
    playing: Option<mpsc::Sender<()>>, // lâché à la destruction : le fil du banc s'arrête aussitôt
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

fn recorder() -> MutexGuard<'static, Option<Recorder>> {
    RECORDER.lock().unwrap_or_else(|e| e.into_inner())
}

/// Appelé dans le fil de rendu à chaque image présentée.
pub fn frame_swapped() {
    let _ = guard("frameSwapped", || recorder().as_mut().map(Recorder::frame));
}

impl qobject::ShellBridge {
    pub fn configure(self: Pin<&mut Self>, translucent: bool, icon_base: &QString, monitors: Vec<Monitor>) {
        let mut this = self.rust_mut();
        this.translucent = translucent;
        this.icon_base = icon_base.clone();
        this.refresh_hz = monitors.first().map_or(60, |m| m.refresh_hz);
        this.monitors = monitors;
    }

    /// # Safety
    /// Voir la déclaration du pont.
    pub unsafe fn set_mask(&self, window: *mut qobject::QWindow, rects: &QList<QVariant>) {
        let _ = guard("setMask", || {
            let region = rects
                .iter()
                .filter_map(|r| r.value::<QRectF>())
                .fold(QRegion::default(), |all, r| all.united(&QRegion::from(&r.to_aligned_rect())));
            // SAFETY: contrat de la méthode ; appel dans le fil de Qt, la fenêtre ne peut pas être détruite pendant.
            if let Some(window) = unsafe { window.as_mut() } {
                // SAFETY: objet C++ jamais déplacé par Rust.
                unsafe { Pin::new_unchecked(window) }.set_mask(&region);
            }
        });
    }

    /// # Safety
    /// Voir la déclaration du pont.
    pub unsafe fn place_launcher(mut self: Pin<&mut Self>, window: *mut qobject::QWindow, anchor_x: f64) {
        let placed = guard("placeLauncher", || {
            // SAFETY: idem `set_mask`.
            let window = unsafe { window.as_ref() }?;
            let (size, hwnd) = ((window.width(), window.height()), window.win_id() as isize);
            s1c_platform::place_bottom(hwnd, size, anchor_x, &self.monitors, self.bench_running)
                .inspect_err(|e| eprintln!("placement du launcher : {e}"))
                .ok()
        });
        if let Ok(Some(hz)) = placed {
            self.as_mut().rust_mut().refresh_hz = hz;
        }
    }

    /// # Safety
    /// Voir la déclaration du pont.
    pub unsafe fn activate(&self, window: *mut qobject::QWindow) {
        let _ = guard("activate", || {
            // SAFETY: idem `set_mask`.
            if let Some(window) = unsafe { window.as_mut() } {
                let hwnd = window.win_id() as isize;
                // SAFETY: objet C++ jamais déplacé par Rust.
                unsafe { Pin::new_unchecked(window) }.request_activate();
                s1c_platform::bring_to_front(hwnd);
            }
        });
    }

    /// # Safety
    /// Voir la déclaration du pont.
    pub unsafe fn order_by_index(&self, rows: *mut qobject::QQuickItem) {
        let _ = guard("orderByIndex", || {
            // SAFETY: contrat de la méthode ; appel dans le fil de Qt.
            if let Some(rows) = unsafe { rows.as_mut() } {
                // SAFETY: objet C++ jamais déplacé par Rust.
                crate::shim::ffi::order_by_index(unsafe { Pin::new_unchecked(rows) });
            }
        });
    }

    /// Joue des actions depuis un fil Rust : délai, puis action dans le fil de Qt, comme le banc C++.
    pub fn play(mut self: Pin<&mut Self>, steps: Vec<(u64, String)>, report_to: Option<String>) {
        self.as_mut().rust_mut().bench_running = true;
        self.as_mut().bench_running_changed();
        if report_to.is_some() {
            *recorder() = Some(Recorder::new());
        }
        let qt = self.qt_thread();
        let (playing, stop) = mpsc::channel::<()>();
        self.as_mut().rust_mut().playing = Some(playing);
        std::thread::spawn(move || {
            for (delay, action) in steps {
                if stop.recv_timeout(Duration::from_millis(delay)) != Err(mpsc::RecvTimeoutError::Timeout) {
                    return;
                }
                let (done, wait) = mpsc::channel();
                let queued = qt.queue(move |shell| {
                    let _ = guard("banc", || match action.as_str() {
                        "quit" => crate::shim::ffi::quit_app(0),
                        _ => {
                            let mark = recorder().as_mut().is_some_and(|r| r.action(&action).expect("mesure"));
                            if !mark {
                                shell.bench_action(&QString::from(&action));
                            }
                        }
                    });
                    let _ = done.send(());
                });
                if queued.is_err() || wait.recv().is_err() {
                    return;
                }
            }
            let Some(path) = report_to else { return };
            let _ = qt.queue(move |shell| {
                let written = guard("rapport", || {
                    let version = "Qt 6.10.3, CXX-Qt 0.10.0";
                    let recorder = recorder().take().expect("banc démarré");
                    let report = recorder.report("hybrid", version, shell.refresh_hz, shell.translucent);
                    std::fs::write(&path, report).expect("écriture du rapport");
                });
                crate::shim::ffi::quit_app(written.is_err() as i32);
            });
        });
    }
}
