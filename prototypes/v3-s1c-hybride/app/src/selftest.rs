//! Sonde de l'autotest : ce que le QML ne peut pas mesurer lui-même. Les vérifications sont dans `qml/SelfTest.qml`.

use crate::catalog_model::{self, qobject::CatalogModel};
use crate::guard::guard;
use crate::shim::ffi;
use core::pin::Pin;
use cxx_qt::Threading;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

#[cxx_qt::bridge]
pub mod qobject {
    // SAFETY: une seule fonction, `unsafe`, dont le contrat est écrit plus bas.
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
        /// Bloque le fil de Qt jusqu'à ce que `total` tâches soient finies (faux si 2 s ne suffisent pas).
        #[qinvokable]
        #[cxx_name = "waitFinished"]
        fn wait_finished(self: &Probe, total: i32) -> bool;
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
        fn cycles(self: &Probe, n: i32) -> bool;
        #[qinvokable]
        fn finish(self: &Probe, report: &QString, ok: bool);
    }
    impl cxx_qt::Threading for Probe {}
}

#[derive(Default)]
pub struct ProbeRust;

static BEATING: AtomicBool = AtomicBool::new(false);
static WORST_US: AtomicU64 = AtomicU64::new(0);
static OUTPUT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

impl qobject::Probe {
    /// # Safety
    /// Voir la déclaration du pont.
    pub unsafe fn watch(&self, model: *mut qobject::QAbstractItemModel) {
        if !model.is_null() {
            // SAFETY: non nul, vivant d'après le contrat.
            unsafe { qobject::attach_model_tester(model) };
        }
    }

    pub fn state(&self) -> QString {
        let text = guard("state", || {
            let (r, c) = (s1c_platform::resources().expect("ressources"), s1c_core::counters());
            let [created, destroyed, wrong_thread, delivered, orphans] = catalog_model::lifetimes();
            json!({
                "handles": r.handles, "gdi": r.gdi, "user": r.user, "threads": r.threads, "privateMib": r.private_mib,
                "submitted": c.submitted, "finished": c.finished, "cancelled": c.cancelled, "running": c.running,
                "workers": c.threads, "workersPerModel": s1c_core::WORKERS, "peak": c.peak, "disordered": c.disordered,
                "interrupted": c.interrupted, "delivered": delivered, "orphans": orphans,
                "created": created, "destroyed": destroyed, "wrongThread": wrong_thread,
            })
            .to_string()
        });
        QString::from(text.unwrap_or_else(|_| "{}".into()))
    }

    pub fn catalog_json(&self) -> QString {
        guard("catalogJson", || std::fs::read_to_string(crate::shared_dir().join("catalog.json")).unwrap_or_default())
            .map(QString::from)
            .unwrap_or_default()
    }

    pub fn block(&self, ms: i32) {
        std::thread::sleep(Duration::from_millis(ms.max(0) as u64));
    }

    pub fn wait_finished(&self, total: i32) -> bool {
        finished_by(total.max(0) as usize)
    }

    pub fn start_heartbeat(self: Pin<&mut Self>) {
        let _ = guard("startHeartbeat", || {
            let qt = self.qt_thread();
            WORST_US.store(0, SeqCst);
            BEATING.store(true, SeqCst);
            s1c_core::spawn(move || {
                while BEATING.load(SeqCst) {
                    let sent = Instant::now();
                    let queued = qt.queue(move |_| {
                        WORST_US.fetch_max(sent.elapsed().as_micros() as u64, SeqCst);
                    });
                    if queued.is_err() {
                        return; // la sonde est détruite
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
        });
    }

    pub fn stop_heartbeat(&self) -> f64 {
        BEATING.store(false, SeqCst);
        WORST_US.load(SeqCst) as f64 / 1000.0
    }

    pub fn cycles(&self, n: i32) -> bool {
        guard("cycles", || {
            // S1C_CYCLES multiplie le nombre d'objets par lot : une fuite par objet grandirait d'autant.
            let factor = std::env::var("S1C_CYCLES").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
            let mut on_time = true;
            let mut orphans = 0;
            let before = catalog_model::lifetimes()[4];
            for i in 0..n * factor {
                let mut model = catalog_model::qobject::new_catalog_model();
                let search = |model: Pin<&mut CatalogModel>, ms| model.search_async(&QString::from("ne"), ms);
                let finished = s1c_core::counters().finished;
                match i % 4 {
                    0 => {}                                 // détruit sans tâche
                    1 => drop(search(model.pin_mut(), 50)), // détruit pendant la tâche
                    2 => {
                        // Détruit entre la fin du travail et la mise en file : le résultat arrive pour un objet mort.
                        let holding = catalog_model::HOLDING.load(SeqCst);
                        model.pin_mut().search_async(&QString::from("!hold"), 0);
                        while catalog_model::HOLDING.load(SeqCst) == holding {
                            std::thread::yield_now();
                        }
                        orphans += 1;
                    }
                    _ => {
                        // Le résultat est déjà dans la file de Qt quand l'objet disparaît.
                        search(model.pin_mut(), 0);
                        on_time &= finished_by(finished + 1);
                    }
                }
            }
            // Chacun de ces résultats doit être compté orphelin, aucun ne doit toucher l'objet détruit.
            let deadline = Instant::now() + Duration::from_secs(2);
            while catalog_model::lifetimes()[4] < before + orphans && Instant::now() < deadline {
                std::thread::yield_now();
            }
            on_time && catalog_model::lifetimes()[4] == before + orphans
        })
        .unwrap_or(false)
    }

    pub fn finish(&self, report: &QString, ok: bool) {
        let written = guard("finish", || OUTPUT.get().map(|path| std::fs::write(path, report.to_string())));
        ffi::quit_app(if ok && matches!(written, Ok(Some(Ok(())))) { 0 } else { 1 });
    }
}

fn finished_by(target: usize) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while s1c_core::counters().finished < target && Instant::now() < deadline {
        std::thread::yield_now();
    }
    s1c_core::counters().finished >= target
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
