//! Sonde de l'autotest du pont (`--bridge-test`, fonctionnalité `selftest`) : ce que le QML ne peut pas mesurer seul.
//! Les vérifications E1 à E5 sont écrites dans `selftest/BridgeTest.qml`.

use crate::faults::{self, Fault};
use crate::guard::guard;
use crate::launcher::{self, qobject::LauncherModel};
use azuria_core::tasks::{self, WORKERS};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QModelIndex, QString};
use serde_json::json;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};

#[cxx_qt::bridge]
pub mod qobject {
    // SAFETY: une seule fonction C++, `unsafe`, dont le contrat est écrit sur sa déclaration.
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("azuria/selftest.h");
        type QAbstractItemModel;
        /// Attache un `QAbstractItemModelTester` fatal au modèle : la moindre incohérence arrête le processus.
        ///
        /// # Safety
        /// `model` doit être vivant ; le testeur, enfant du modèle, meurt avec lui.
        #[rust_name = "attach_model_tester"]
        #[namespace = "azuria"]
        unsafe fn attachModelTester(model: *mut QAbstractItemModel);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type BridgeProbe = super::BridgeProbeRust;

        /// # Safety
        /// `model` vient du QML : modèle vivant, ou nul.
        #[qinvokable]
        unsafe fn watch(self: &BridgeProbe, model: *mut QAbstractItemModel);
        /// Ressources du processus, compteurs des tâches et cycle de vie des modèles, en JSON.
        #[qinvokable]
        fn state(self: &BridgeProbe) -> QString;
        #[qinvokable]
        #[cxx_name = "catalogJson"]
        fn catalog_json(self: &BridgeProbe) -> QString;
        /// Arme ou désarme une panne : command, task, receive, stubborn.
        #[qinvokable]
        fn fault(self: &BridgeProbe, name: &QString, on: bool) -> bool;
        /// Le prochain appel gardé qui porte ce nom paniquera dès son entrée.
        #[qinvokable]
        #[cxx_name = "strikeEntry"]
        fn strike_entry(self: &BridgeProbe, entry: &QString);
        /// Provoque une panique à chaque entrée de `LauncherModel`. Rend celles qui ne l'ont pas rattrapée, en texte.
        #[qinvokable]
        #[cxx_name = "unguardedEntries"]
        fn unguarded_entries(self: &BridgeProbe) -> QString;
        /// Travail simulé ajouté aux prochaines recherches, en millisecondes.
        #[qinvokable]
        #[cxx_name = "setTaskDelay"]
        fn set_task_delay(self: &BridgeProbe, ms: i32);
        /// Bloque le fil de Qt jusqu'à ce que toutes les tâches soumises soient finies (faux après 2 s) : un résultat
        /// livré attend alors dans la file de Qt, et aucune autre tâche ne peut finir pendant le contrôle.
        #[qinvokable]
        #[cxx_name = "waitIdle"]
        fn wait_idle(self: &BridgeProbe) -> bool;
        /// Bloque le fil de Qt (pour éprouver la sonde elle-même).
        #[qinvokable]
        fn block(self: &BridgeProbe, ms: i32);
        /// Mesure depuis un fil Rust le temps que met le fil de Qt à répondre, toutes les 2 ms.
        #[qinvokable]
        #[cxx_name = "startHeartbeat"]
        fn start_heartbeat(self: Pin<&mut BridgeProbe>);
        /// Pire attente observée (ms), et arrêt de la mesure.
        #[qinvokable]
        #[cxx_name = "stopHeartbeat"]
        fn stop_heartbeat(self: &BridgeProbe) -> f64;
        /// Perd exprès `kib` Kio de tas : la jauge d'E4 doit les voir.
        #[qinvokable]
        fn leak(self: &BridgeProbe, kib: i32);
        /// `n` modèles créés puis détruits sur-le-champ : avant, pendant ou après la mise en file d'un résultat.
        #[qinvokable]
        fn cycles(self: &BridgeProbe, n: i32) -> bool;
        /// Fin de l'autotest : les contrôles du QML, en JSON. Le QML quitte ensuite ; Rust ajoute les siens à la sortie.
        #[qinvokable]
        fn finish(self: &BridgeProbe, report: &QString);
        /// Appelé par `BridgeTest.qml` dès sa création : sans lui, Rust ne lance pas la boucle d'événements.
        #[qinvokable]
        fn started(self: &BridgeProbe);
    }
    impl cxx_qt::Threading for BridgeProbe {}
}

#[derive(Default)]
pub struct BridgeProbeRust;

/// Catalogue de démonstration, le même que celui des tests du cœur.
pub const DEMO_CATALOG: &str = include_str!("../../core/tests/data/catalog.json");

static OVERLAPS: AtomicUsize = AtomicUsize::new(0); // destructions pendant lesquelles une mise en file était en cours
static BEATING: AtomicBool = AtomicBool::new(false);
static WORST_US: AtomicU64 = AtomicU64::new(0);
/// Contrôles rendus par le QML, lus par `bridge_test` à la sortie de la boucle.
pub(crate) static REPORT: Mutex<Option<String>> = Mutex::new(None);
/// La scène de l'autotest s'est créée.
pub(crate) static STARTED: AtomicBool = AtomicBool::new(false);

impl qobject::BridgeProbe {
    /// # Safety
    /// Voir la déclaration du pont.
    pub unsafe fn watch(&self, model: *mut qobject::QAbstractItemModel) {
        let _ = guard("BridgeProbe.watch", || {
            if !model.is_null() {
                // SAFETY: non nul, vivant d'après le contrat ; appel dans le fil de Qt.
                unsafe { qobject::attach_model_tester(model) };
            }
        });
    }

    pub fn state(&self) -> QString {
        let text = guard("BridgeProbe.state", || {
            // Un relevé en échec vaut des zéros, donc « stable » : `measured` le dit, et E4 le vérifie.
            let measured = azuria_platform::process::resources();
            let r = measured.as_ref().copied().unwrap_or_default();
            let (c, l) = (tasks::counters(), launcher::lifetimes());
            json!({
                "measured": measured.is_ok(),
                "handles": r.handles, "gdi": r.gdi, "user": r.user, "threads": r.threads, "privateMib": r.private_mib,
                "heapKib": r.heap_kib,
                "submitted": c.submitted, "finished": c.finished, "cancelled": c.cancelled, "running": c.running,
                "workers": c.threads, "workersPerModel": WORKERS, "peak": c.peak, "disordered": c.disordered,
                "interrupted": c.interrupted,
                "created": l.created, "destroyed": l.destroyed, "wrongThread": l.wrong_thread,
                "delivered": l.delivered, "orphans": l.orphans, "crossed": l.crossed,
                "overlaps": OVERLAPS.load(SeqCst), "longestStorm": launcher::LONGEST_STORM.load(SeqCst),
                "caught": crate::guard::caught().0,
            })
            .to_string()
        });
        QString::from(text.unwrap_or_else(|_| "{}".into()).as_str())
    }

    pub fn catalog_json(&self) -> QString {
        QString::from(DEMO_CATALOG)
    }

    pub fn fault(&self, name: &QString, on: bool) -> bool {
        guard("BridgeProbe.fault", || {
            let fault = match name.to_string().as_str() {
                "command" => Fault::PanicInCommand,
                "task" => Fault::PanicInTask,
                "receive" => Fault::PanicOnReceive,
                "stubborn" => Fault::Stubborn,
                _ => return false,
            };
            faults::arm(fault, on);
            true
        })
        .unwrap_or(false)
    }

    pub fn strike_entry(&self, entry: &QString) {
        let _ = guard("BridgeProbe.strikeEntry", || faults::arm_entry(&entry.to_string()));
    }

    pub fn unguarded_entries(&self) -> QString {
        let text = guard("BridgeProbe.unguardedEntries", || unguarded_entries().join(", "));
        QString::from(text.unwrap_or_else(|text| text).as_str())
    }

    pub fn set_task_delay(&self, ms: i32) {
        faults::set_delay_ms(u64::try_from(ms).unwrap_or(0));
    }

    pub fn block(&self, ms: i32) {
        std::thread::sleep(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
    }

    pub fn wait_idle(&self) -> bool {
        soon(|| {
            let c = tasks::counters();
            c.running == 0 && c.finished == c.submitted
        })
    }

    pub fn start_heartbeat(self: Pin<&mut Self>) {
        let _ = guard("BridgeProbe.startHeartbeat", || {
            let qt = self.qt_thread();
            WORST_US.store(0, SeqCst);
            BEATING.store(true, SeqCst);
            tasks::spawn(move || {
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

    pub fn leak(&self, kib: i32) {
        let _ = guard("BridgeProbe.leak", || {
            for _ in 0..kib {
                std::mem::forget(std::hint::black_box(vec![1u8; 1024]));
            }
        });
    }

    pub fn cycles(&self, n: i32) -> bool {
        guard("BridgeProbe.cycles", || cycles(n)).unwrap_or(false)
    }

    pub fn started(&self) {
        STARTED.store(true, SeqCst);
    }

    pub fn finish(&self, report: &QString) {
        let _ = guard("BridgeProbe.finish", || {
            if let Ok(mut slot) = REPORT.lock() {
                *slot = Some(report.to_string());
            }
        });
    }
}

/// Chaque entrée de `LauncherModel` panique une fois : `guard` doit la compter, et l'appel rendre sa valeur de repli.
/// La commande différée et la réception, qui passent par la file de Qt, sont éprouvées par le QML.
fn unguarded_entries() -> Vec<String> {
    let mut missed = Vec::new();
    let mut struck = |entry: &str, call: &mut dyn FnMut() -> bool| {
        let before = crate::guard::caught().0;
        faults::arm_entry(entry);
        let fallback = call();
        let skipped = faults::disarm_entry();
        let (count, last) = crate::guard::caught();
        if skipped || !fallback || count != before + 1 || !last.starts_with(entry) {
            missed.push(entry.to_owned());
        }
    };
    struck("LauncherModel (création)", &mut || {
        let model = launcher::qobject::new_launcher_model();
        model.rust().count == 0 && !model.rust().error_text.is_empty()
    });
    let mut model = launcher::qobject::new_launcher_model();
    let (root, rows) = (QModelIndex::default(), model.rust().count);
    let first = model.index(0, 0, &root);
    struck("LauncherModel.data", &mut || !model.data(&first, launcher::NAME).is_valid());
    struck("LauncherModel.rowCount", &mut || model.row_count(&root) == 0);
    struck("LauncherModel.roleNames", &mut || model.role_names().is_empty());
    struck("LauncherModel.get", &mut || model.get(0).is_empty());
    struck("LauncherModel.select", &mut || !model.pin_mut().select(1));
    struck("LauncherModel.toggleFavorite", &mut || !model.pin_mut().toggle_favorite(0));
    struck("LauncherModel.search", &mut || model.pin_mut().search(&QString::from("ne")) == 0);
    struck("LauncherModel.query", &mut || {
        model.pin_mut().set_query(QString::from("ne"));
        model.rust().count == rows && !model.rust().error_text.is_empty()
    });
    // Témoin : sans panne, les mêmes appels répondent. Sinon, les valeurs de repli ne prouveraient rien.
    let alive = rows > 0
        && model.data(&first, launcher::NAME).is_valid()
        && model.row_count(&root) == rows
        && !model.role_names().is_empty()
        && !model.get(0).is_empty();
    if !alive {
        missed.push("témoin sans panne".to_owned());
    }
    missed
}

/// Cinq façons de détruire un modèle, à tour de rôle : sans tâche, pendant le travail, juste avant la mise en file,
/// pendant la mise en file, et après (résultat dans la file, pas encore traité). Chacune est atteinte, objet par objet.
fn cycles(n: i32) -> bool {
    let before = launcher::lifetimes();
    let search = |model: Pin<&mut LauncherModel>, text: &str| model.search(&QString::from(text));
    let (mut reached, mut orphans, mut storms) = (true, 0, 0);
    for i in 0..n {
        let mut model = launcher::qobject::new_launcher_model();
        match i % 5 {
            0 => {} // détruit sans tâche
            1 => {
                faults::set_delay_ms(50);
                search(model.pin_mut(), "ne");
                faults::set_delay_ms(0);
            }
            2 => {
                let holding = launcher::HOLDING.load(SeqCst);
                faults::arm(Fault::HoldBeforeQueue, true);
                search(model.pin_mut(), "ne");
                reached &= soon(|| launcher::HOLDING.load(SeqCst) > holding);
                drop(model);
                orphans += 1;
                reached &= soon(|| launcher::lifetimes().orphans == before.orphans + orphans);
            }
            3 => {
                launcher::STORM.store(0, SeqCst);
                launcher::STRIKING.store(false, SeqCst);
                faults::arm(Fault::Storm, true);
                search(model.pin_mut(), "ne");
                reached &= soon(|| launcher::STORM.load(SeqCst) > 20);
                // Sur une machine chargée, ce fil revient tard et la rafale dort entre deux appels : on la relance d'abord.
                // Et on l'attend sans rendre la main, sinon elle se rendort avant la destruction.
                launcher::STRIKING.store(true, SeqCst);
                let seen = launcher::STORM.load(SeqCst);
                reached &= wait(|| launcher::STORM.load(SeqCst) > seen + 2, std::hint::spin_loop);
                let start = Instant::now();
                drop(model);
                let end = Instant::now();
                storms += 1;
                reached &= soon(|| launcher::lifetimes().crossed == before.crossed + storms);
                // Un appel précis était-il en cours pendant la destruction ? On compare les heures.
                let calls = launcher::LAST_CALLS.lock().unwrap_or_else(|e| e.into_inner());
                let overlap = calls.iter().any(|(enter, exit)| *enter < end && start < *exit);
                OVERLAPS.fetch_add(usize::from(overlap), SeqCst);
            }
            _ => {
                let delivered = model.rust().delivered.clone();
                search(model.pin_mut(), "ne");
                reached &= soon(|| delivered.load(SeqCst) == 1);
            }
        }
    }
    let after = |count: usize, now: usize, then: usize| now - then == count;
    reached
        && soon(|| {
            let l = launcher::lifetimes();
            after(orphans, l.orphans, before.orphans) && after(storms, l.crossed, before.crossed)
        })
}

/// Attend une condition, 2 s au plus : aucun essai ne peut bloquer l'autotest.
fn soon(condition: impl Fn() -> bool) -> bool {
    wait(condition, std::thread::yield_now)
}

fn wait(condition: impl Fn() -> bool, pause: fn()) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !condition() {
        if Instant::now() > deadline {
            return false;
        }
        pause();
    }
    true
}
