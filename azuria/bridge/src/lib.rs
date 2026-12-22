//! Pont entre le cœur d'Azuria et Qt Quick (CXX-Qt).
//!
//! Seul crate de l'espace de travail à dépendre de `cxx` et de `cxx-qt` ; tout le C++ et tout l'`unsafe` du pont sont
//! ici. La CI refuse ces dépendances ailleurs (ADR-0001, §4). Le cœur n'expose jamais de type Qt.

mod app_bridge;
pub mod guard;

use azuria_core::health::Report;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

/// Fichier d'entrée de l'interface, dans le module QML `Azuria` construit par `build.rs`.
const MAIN_QML: &str = "qrc:/qt/qml/Azuria/qml/Main.qml";

/// Démarre Qt, charge l'interface, et complète `report` avec ce qui a été observé. Renvoie 0 si tout est bon.
///
/// Le socle n'affiche encore rien (le cadre arrive au lot 1.4) : il ne lance pas de boucle d'événements à vide et rend
/// la main dès l'interface chargée.
pub fn run(report: &mut Report) -> i32 {
    // Enregistrement du module QML et des objets du pont. CXX-Qt documente `init_crate!` pour forcer l'initialisation
    // d'un crate lié comme bibliothèque, ce qui est le cas de ce pont. Sans ces appels, l'autotest passe aussi
    // aujourd'hui (vérifié le 22 décembre 2026) : ils protègent d'un éditeur de liens qui écarterait ces fonctions.
    cxx_qt::init_crate!(cxx_qt_lib);
    cxx_qt::init_crate!(azuria_bridge);

    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from(azuria_core::NAME));
        app.as_mut().set_application_version(&QString::from(azuria_core::version()));
    }
    // Ordre de destruction : le moteur QML (déclaré après) est détruit avant l'application.
    let mut engine = QQmlApplicationEngine::new();
    let Some(engine_ref) = engine.as_mut() else {
        report.check("moteur QML", false, "QQmlApplicationEngine::new a rendu un pointeur nul");
        return 1;
    };
    report.check("moteur QML", true, "créé");
    app_bridge::forget_ready();
    engine_ref.load(&QUrl::from(MAIN_QML));

    // `load` est synchrone pour une ressource compilée : `Main.qml` a déjà appelé `AppBridge.ready` s'il s'est chargé.
    match app_bridge::seen_by_qml() {
        Some(seen) => {
            report.check("interface chargée", true, MAIN_QML);
            report.equal("version vue par l'interface", azuria_core::version(), &seen);
        }
        None => {
            report.check("interface chargée", false, format!("{MAIN_QML} n'a pas signalé AppBridge.ready"));
        }
    }
    i32::from(!report.passed())
}
