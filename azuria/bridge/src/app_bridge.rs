//! `AppBridge` : ce que l'interface sait de l'application. Pour le socle, la version et un signal « QML prêt ».
//!
//! Le pont ne décide rien : il traduit (ADR-0001, §4). Le contrat vu par le QML est décrit dans `bridge/README.md`.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, version, READ, CONSTANT)]
        type AppBridge = super::AppBridgeRust;

        /// Appelé par `Main.qml` une fois chargé, avec la version qu'il lit à travers le pont.
        #[qinvokable]
        fn ready(self: &AppBridge, seen_version: &QString);
    }
}

use cxx_qt_lib::QString;
use std::sync::Mutex;

/// Ce que le QML a signalé en dernier : la version lue par l'interface. `None` tant que rien n'est chargé.
static READY: Mutex<Option<String>> = Mutex::new(None);

/// Oublie tout signal précédent : appelé avant chaque chargement, pour qu'un ancien `ready` ne passe pas pour le nouveau.
pub(crate) fn forget_ready() {
    if let Ok(mut ready) = READY.lock() {
        *ready = None;
    }
}

/// Version lue par le QML, si le QML s'est chargé et a appelé `ready` depuis le dernier `forget_ready`. Un verrou
/// empoisonné donne `None` : un échec, jamais un faux succès.
pub(crate) fn seen_by_qml() -> Option<String> {
    READY.lock().map(|r| r.clone()).unwrap_or(None)
}

pub struct AppBridgeRust {
    version: QString,
}

impl Default for AppBridgeRust {
    fn default() -> Self {
        Self { version: QString::from(azuria_core::version()) }
    }
}

impl qobject::AppBridge {
    fn ready(&self, seen_version: &QString) {
        let _ = crate::guard::guard("AppBridge.ready", || {
            let seen = seen_version.to_string();
            if let Ok(mut ready) = READY.lock() {
                *ready = Some(seen);
            }
        });
    }
}
