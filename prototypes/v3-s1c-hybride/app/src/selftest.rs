//! Sonde de l'autotest : ce que le QML ne peut pas mesurer lui-même. Les vérifications sont dans `qml/SelfTest.qml`.

use crate::catalog_model::{self, qobject::CatalogModel};
use crate::shim::ffi;
use core::pin::Pin;
use cxx_qt::Threading;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("s1c-app/src/selftest.h");
        type QAbstractItemModel;
        /// # Safety
        /// `model` doit être vivant.
        #[rust_name = "attach_model_tester"]
        unsafe fn attachModelTester(model: *mut QAbstractItemModel);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type Probe = super::ProbeRust;

        /// Vérifie en continu la cohérence du modèle ; la moindre erreur arrête le processus.
        /// # Safety
        /// `model` vient du QML : modèle vivant, ou nul.
        #[qinvokable]
        unsafe fn watch(self: &Probe, model: *mut QAbstractItemModel);
        /// Ressources du processus et compteurs du cœur, en JSON.
        #[qinvokable]
        fn state(self: &Probe) -> QString;
        #[qinvokable]
        #[cxx_name = "catalogJson"]
        fn catalog_json(self: &Probe) -> QString;
        /// Bloque le fil de Qt (pour éprouver la sonde elle-même, ou laisser une file se remplir).
        #[qinvokable]
        fn block(self: &Probe, ms: i32);
        /// Mesure depuis un fil Rust le temps que met le fil de Qt à répondre, toutes les 2 ms.
        #[qinvokable]
        #[cxx_name = "startHeartbeat"]
        fn start_heartbeat(self: Pin<&mut Probe>);
        /// Pire attente observée (ms), et arrêt.
        #[qinvokable]
        #[cxx_name = "stopHeartbeat"]
        fn stop_heartbeat(self: &Probe) -> f64;
        /// `n` modèles créés puis détruits **sur-le-champ** : avant, pendant ou après la mise en file d'un résultat.
        #[qinvokable]
        fn cycles(self: &Probe, n: i32);
        #[qinvokable]
        fn finish(self: &Probe, report: &QString, ok: bool);
    }
    impl cxx_qt::Threading for Probe {}
}

#[derive(Default)]
pub struct ProbeRust;

static BEATING: AtomicBool = AtomicBool::new(false);
static WORST_US: AtomicU64 = AtomicU64::new(0);
static PENDING: AtomicUsize = AtomicUsize::new(0);
static OUTPUT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

impl qobject::Probe {
    /// # Safety
    /// Voir la déclaration du pont.
    pub unsafe fn watch(&self, model: *mut qobject::QAbstractItemModel) {
        if !model.is_null() {
            // SAFETY : non nul, vivant d'après le contrat.
            unsafe { qobject::attach_model_tester(model) };
        }
    }

    pub fn state(&self) -> QString {
        let (r, c) = (s1c_platform::resources().expect("ressources"), s1c_core::counters());
        let (created, destroyed, wrong_thread) = catalog_model::lifetimes();
        let value = json!({
            "handles": r.handles, "gdi": r.gdi, "user": r.user, "threads": r.threads, "privateMib": r.private_mib,
            "submitted": c.submitted, "finished": c.finished, "cancelled": c.cancelled, "running": c.running,
            "workers": c.threads, "workersPerModel": s1c_core::WORKERS,
            "created": created, "destroyed": destroyed, "wrongThread": wrong_thread,
        });
        QString::from(value.to_string())
    }

    pub fn catalog_json(&self) -> QString {
        QString::from(std::fs::read_to_string(crate::shared_dir().join("catalog.json")).unwrap_or_default())
    }

    pub fn block(&self, ms: i32) {
        std::thread::sleep(Duration::from_millis(ms as u64));
    }

    pub fn start_heartbeat(self: Pin<&mut Self>) {
        let qt = self.qt_thread();
        WORST_US.store(0, SeqCst);
        BEATING.store(true, SeqCst);
        std::thread::spawn(move || {
            while BEATING.load(SeqCst) {
                let sent = Instant::now();
                PENDING.fetch_add(1, SeqCst);
                let _ = qt.queue(move |_| {
                    WORST_US.fetch_max(sent.elapsed().as_micros() as u64, SeqCst);
                    PENDING.fetch_sub(1, SeqCst);
                });
                std::thread::sleep(Duration::from_millis(2));
            }
        });
    }

    pub fn stop_heartbeat(&self) -> f64 {
        BEATING.store(false, SeqCst);
        WORST_US.load(SeqCst) as f64 / 1000.0
    }

    pub fn cycles(&self, n: i32) {
        // S1C_CYCLES multiplie le nombre d'objets par lot : une fuite par objet grandirait d'autant.
        let factor = std::env::var("S1C_CYCLES").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        for i in 0..n * factor {
            let mut model = catalog_model::qobject::new_catalog_model();
            let search = |model: Pin<&mut CatalogModel>, ms| model.search_async(&QString::from("ne"), ms);
            match i % 3 {
                0 => {} // détruit sans tâche
                1 => drop(search(model.pin_mut(), 50)),
                _ => {
                    // Le résultat est déjà dans la file de Qt quand l'objet disparaît.
                    let before = s1c_core::counters().finished;
                    search(model.pin_mut(), 0);
                    let deadline = Instant::now() + Duration::from_secs(2);
                    while s1c_core::counters().finished == before && Instant::now() < deadline {
                        std::thread::yield_now();
                    }
                }
            }
        }
    }

    pub fn finish(&self, report: &QString, ok: bool) {
        let written = OUTPUT.get().map(|path| std::fs::write(path, report.to_string()));
        ffi::quit_app(if ok && matches!(written, Some(Ok(()))) { 0 } else { 1 });
    }
}

pub fn run(
    app: Pin<&mut QGuiApplication>,
    mut engine: Pin<&mut QQmlApplicationEngine>,
    out: &str,
) -> Result<i32, Box<dyn std::error::Error>> {
    let _ = OUTPUT.set(out.into());
    if ffi::load_window(engine.as_mut(), &QString::from("Scene"), &QString::from("SelfTest")).is_null() {
        return Err("SelfTest.qml ne se charge pas".into());
    }
    Ok(app.exec())
}
