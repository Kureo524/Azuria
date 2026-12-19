//! Sonde de l'autotest : ce que le QML ne peut pas mesurer lui-même. Les vérifications sont dans `qml/SelfTest.qml`.

use crate::catalog_model::{self, qobject::CatalogModel};
use crate::guard::guard;
use crate::shim::ffi;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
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

static OVERLAPS: AtomicUsize = AtomicUsize::new(0); // destructions pendant lesquelles un appel de mise en file était en cours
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
            let [created, destroyed, wrong_thread, delivered, orphans, crossed] = catalog_model::lifetimes();
            json!({
                "handles": r.handles, "gdi": r.gdi, "user": r.user, "threads": r.threads, "privateMib": r.private_mib,
                "submitted": c.submitted, "finished": c.finished, "cancelled": c.cancelled, "running": c.running,
                "workers": c.threads, "workersPerModel": s1c_core::WORKERS, "peak": c.peak, "disordered": c.disordered,
                "interrupted": c.interrupted, "delivered": delivered, "orphans": orphans, "crossed": crossed, "overlaps": OVERLAPS.load(SeqCst),
                "longestStorm": catalog_model::LONGEST_STORM.load(SeqCst),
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
        soon(|| s1c_core::counters().finished >= total.max(0) as usize)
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
            let before = catalog_model::lifetimes();
            let (mut reached, mut orphans, mut storms) = (true, 0, 0);
            for i in 0..n * factor {
                let mut model = catalog_model::qobject::new_catalog_model();
                let search =
                    |model: Pin<&mut CatalogModel>, text: &str, ms| model.search_async(&QString::from(text), ms);
                match i % 5 {
                    0 => {} // détruit sans tâche
                    1 => {
                        search(model.pin_mut(), "ne", 50);
                    } // détruit pendant le travail
                    2 => {
                        // Juste avant la mise en file : le résultat arrive pour un objet mort.
                        let holding = catalog_model::HOLDING.load(SeqCst);
                        search(model.pin_mut(), "!hold", 0);
                        reached &= soon(|| catalog_model::HOLDING.load(SeqCst) > holding);
                        drop(model);
                        orphans += 1;
                        reached &= soon(|| catalog_model::lifetimes()[4] == before[4] + orphans); // celui-ci, tout de suite
                    }
                    3 => {
                        // Pendant la mise en file : le fil de travail ne fait que ça quand l'objet disparaît.
                        catalog_model::STORM.store(0, SeqCst);
                        search(model.pin_mut(), "!storm", 0);
                        reached &= soon(|| catalog_model::STORM.load(SeqCst) > 20);
                        let start = Instant::now();
                        drop(model);
                        let end = Instant::now();
                        storms += 1;
                        reached &= soon(|| catalog_model::lifetimes()[5] == before[5] + storms);
                        // Un appel précis était-il en cours pendant la destruction ? On compare les heures.
                        let calls = catalog_model::LAST_CALLS.lock().unwrap_or_else(|e| e.into_inner());
                        let overlap = calls.iter().any(|(enter, exit)| *enter < end && start < *exit);
                        OVERLAPS.fetch_add(overlap as usize, SeqCst);
                    }
                    _ => {
                        // Après : le résultat de **ce** modèle est dans la file de Qt, pas encore traité.
                        let delivered = model.rust().delivered.clone();
                        search(model.pin_mut(), "ne", 0);
                        reached &= soon(|| delivered.load(SeqCst) == 1);
                    }
                }
            }
            let done = |k: usize, count: usize| catalog_model::lifetimes()[k] - before[k] == count;
            reached && soon(|| done(4, orphans) && done(5, storms))
        })
        .unwrap_or(false)
    }

    pub fn finish(&self, report: &QString, ok: bool) {
        let written = guard("finish", || OUTPUT.get().map(|path| std::fs::write(path, report.to_string())));
        ffi::quit_app(if ok && matches!(written, Ok(Some(Ok(())))) { 0 } else { 1 });
    }
}

/// Attend une condition, 2 s au plus : aucun essai ne peut bloquer le banc.
fn soon(condition: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !condition() {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::yield_now();
    }
    true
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
