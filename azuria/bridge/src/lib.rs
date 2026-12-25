//! Pont entre le cœur d'Azuria et Qt Quick (CXX-Qt).
//!
//! Seul crate de l'espace de travail à dépendre de `cxx` et de `cxx-qt` ; tout le C++ et tout l'`unsafe` du pont sont
//! ici. La CI refuse ces dépendances ailleurs (ADR-0001, §4). Le cœur n'expose jamais de type Qt.
//!
//! Trois entrées : `Interface` (l'interface d'Azuria, chargée puis tenue en vie), `scene` (la scène du design system, interactive)
//! et `render` (la planche : chaque état rendu en image, avec ses contrôles). Avec la fonctionnalité `selftest`, une
//! quatrième : `bridge_test`, l'autotest du pont (critères E1 à E5).

mod app_bridge;
mod design;
mod faults;
pub mod guard;
pub mod launcher;
#[cfg(feature = "selftest")]
mod probe;
mod surface;

use azuria_core::health::Report;
use azuria_core::tokens::Tokens;
use cxx::UniquePtr;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Fichier d'entrée de l'interface, dans le module QML `Azuria` construit par `build.rs`.
const MAIN_QML: &str = "qrc:/qt/qml/Azuria/qml/Main.qml";
/// La scène du design system : fond, cadre, launcher, satellite, planche des états.
const SCENE_QML: &str = "qrc:/qt/qml/Azuria/qml/Scene.qml";
/// Jetons livrés, compilés dans l'exécutable.
pub const SHIPPED_TOKENS: &str = include_str!("../../ui/tokens.json");

/// Application et moteur QML. Ordre de destruction : le moteur (déclaré en premier ici) avant l'application.
struct Qt {
    engine: UniquePtr<QQmlApplicationEngine>,
    app: UniquePtr<QGuiApplication>,
}

fn start(samples: i32) -> Qt {
    // Enregistrement du module QML et des objets du pont. CXX-Qt documente `init_crate!` pour forcer l'initialisation
    // d'un crate lié comme bibliothèque, ce qui est le cas de ce pont. Sans ces appels, l'autotest passe aussi
    // aujourd'hui (vérifié le 22 décembre 2026) : ils protègent d'un éditeur de liens qui écarterait ces fonctions.
    cxx_qt::init_crate!(cxx_qt_lib);
    cxx_qt::init_crate!(azuria_bridge);
    if samples > 1 {
        surface::ffi::set_default_samples(samples);
    }
    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from(azuria_core::NAME));
        app.as_mut().set_application_version(&QString::from(azuria_core::version()));
    }
    Qt { engine: QQmlApplicationEngine::new(), app }
}

/// L'interface d'Azuria, chargée. La détruire arrête Qt : après la fin de tout fil qui peut appeler [`quit`].
pub struct Interface(Qt);

impl Interface {
    /// Démarre Qt, charge l'interface, et complète `report` avec ce qui a été observé. `None` si un contrôle échoue.
    pub fn load(report: &mut Report) -> Option<Interface> {
        let mut qt = start(0);
        let Some(engine) = qt.engine.as_mut() else {
            report.check("moteur QML", false, "QQmlApplicationEngine::new a rendu un pointeur nul");
            return None;
        };
        report.check("moteur QML", true, "créé");
        app_bridge::forget_ready();
        engine.load(&QUrl::from(MAIN_QML));

        // `load` est synchrone pour une ressource compilée : `Main.qml` a déjà appelé `AppBridge.ready` s'il s'est chargé.
        let Some(seen) = app_bridge::seen_by_qml() else {
            report.check("interface chargée", false, format!("{MAIN_QML} n'a pas signalé AppBridge.ready"));
            return None;
        };
        report.check("interface chargée", true, MAIN_QML);
        let same = seen == azuria_core::version();
        report.equal("version vue par l'interface", azuria_core::version(), &seen);
        same.then_some(Interface(qt))
    }

    /// Tient l'interface en vie jusqu'à [`quit`]. Rend le code de sortie de Qt.
    pub fn exec(&mut self) -> i32 {
        self.0.app.as_mut().map_or(1, |app| app.exec())
    }
}

/// Arrête [`Interface::exec`], depuis n'importe quel fil.
pub fn quit() {
    surface::ffi::request_quit();
}

/// Charge la scène et lance la boucle d'événements. `watch` : fichier de jetons surveillé pour la retouche en direct.
/// `windowed` : dans une fenêtre plutôt qu'en plein écran. Rend le code de sortie de Qt.
pub fn scene(tokens: &Tokens, watch: Option<PathBuf>, windowed: bool) -> i32 {
    design::prepare(design::Setup {
        tokens: tokens.text().to_owned(),
        watch,
        mode: if windowed { "window" } else { "fullscreen" },
        ..design::Setup::default()
    });
    let mut qt = start(8);
    let Some(engine) = qt.engine.as_mut() else { return 1 };
    engine.load(&QUrl::from(SCENE_QML));
    // `load` est synchrone : une scène qui ne s'est pas créée ne lance pas une boucle sans fenêtre, impossible à quitter.
    if !design::loaded() {
        eprintln!("azuria: {SCENE_QML} ne s'est pas chargée (voir les alertes de Qt ci-dessus)");
        return 1;
    }
    match qt.app.as_mut() {
        Some(app) => app.exec(),
        None => 1,
    }
}

/// Rend chaque état de la scène dans `out` (une image PNG par pose, à l'échelle de `QT_SCALE_FACTOR`), et complète
/// `report` avec les contrôles de chaque pose : alignements, débordements, libellés coupés, pixels dessinés.
pub fn render(tokens: &Tokens, out: &Path, size: (i32, i32), report: &mut Report) {
    if let Err(e) = std::fs::create_dir_all(out) {
        report.check("dossier de rendu", false, e.to_string());
        return;
    }
    design::prepare(design::Setup {
        tokens: tokens.text().to_owned(),
        watch: None,
        mode: "render",
        out_dir: out.to_string_lossy().replace('\\', "/"),
        size,
    });
    let mut qt = start(8);
    let Some(engine) = qt.engine.as_mut() else {
        report.check("moteur QML", false, "pointeur nul");
        return;
    };
    engine.load(&QUrl::from(SCENE_QML));
    if !design::loaded() {
        report.check("scène chargée", false, format!("{SCENE_QML} ne s'est pas chargée (voir la sortie d'erreur)"));
        return;
    }
    report.check("scène chargée", true, SCENE_QML);
    if let Some(app) = qt.app.as_mut() {
        app.exec();
    }
    let Some(text) = design::finished() else {
        report.check("planche rendue", false, "la scène n'est pas allée au bout (voir la sortie d'erreur)");
        return;
    };
    let Ok(Value::Object(poses)) = serde_json::from_str::<Value>(&text) else {
        report.check("planche rendue", false, "contrôles illisibles");
        return;
    };
    report.check("planche rendue", !poses.is_empty(), format!("{} poses", poses.len()));
    for (pose, checks) in &poses {
        for c in checks.as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("?");
            let detail = c["detail"].as_str().unwrap_or("");
            report.check(format!("{pose} : {name}"), c["ok"].as_bool().unwrap_or(false), detail);
        }
    }
}

/// Scène de l'autotest du pont, compilée seulement avec la fonctionnalité `selftest`.
#[cfg(feature = "selftest")]
const BRIDGE_TEST_QML: &str = "qrc:/qt/qml/Azuria/selftest/BridgeTest.qml";

/// Autotest du pont (critères E1 à E5 de S1-c, sur le code de production) : le catalogue de démonstration, un vrai
/// moteur QML, des pannes provoquées à chaque frontière. Complète `report` avec les contrôles du QML, puis vérifie
/// qu'aucun fil ni aucune tâche ne reste après l'arrêt, une recherche longue étant en cours au moment de quitter.
#[cfg(feature = "selftest")]
pub fn bridge_test(report: &mut Report) {
    use azuria_core::catalog::Catalog;
    use std::sync::atomic::Ordering::SeqCst;
    match Catalog::parse(probe::DEMO_CATALOG) {
        Ok(catalog) => {
            report.check("catalogue de démonstration", launcher::install_catalog(catalog), "240 entrées");
        }
        Err(e) => {
            report.check("catalogue de démonstration", false, e.to_string());
            return;
        }
    }
    let mut qt = start(0);
    let Some(engine) = qt.engine.as_mut() else {
        report.check("moteur QML", false, "pointeur nul");
        return;
    };
    engine.load(&QUrl::from(BRIDGE_TEST_QML));
    if !probe::STARTED.load(SeqCst) {
        report.check("scène de l'autotest chargée", false, format!("{BRIDGE_TEST_QML} (voir la sortie d'erreur)"));
        return;
    }
    report.check("scène de l'autotest chargée", true, BRIDGE_TEST_QML);
    if let Some(app) = qt.app.as_mut() {
        app.exec();
    }
    let text = probe::REPORT.lock().ok().and_then(|mut r| r.take());
    match text.as_deref().map(serde_json::from_str::<Value>) {
        Some(Ok(value)) => {
            for c in value["checks"].as_array().into_iter().flatten() {
                let name = format!("{} · {}", c["id"].as_str().unwrap_or("?"), c["name"].as_str().unwrap_or("?"));
                let detail = match &c["detail"] {
                    Value::String(s) => s.clone(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                };
                report.check(name, c["ok"].as_bool().unwrap_or(false), detail);
            }
        }
        _ => {
            report.check("autotest du pont terminé", false, "aucun rapport du QML (voir la sortie d'erreur)");
        }
    }
    // Arrêt complet : le moteur et ses modèles sont détruits pendant une recherche longue ; plus rien ne doit tourner.
    let start = std::time::Instant::now();
    drop(qt);
    let idle = azuria_core::tasks::wait_idle(std::time::Duration::from_secs(2));
    let c = azuria_core::tasks::counters();
    report.check(
        "E4 · arrêt pendant une recherche : aucun fil ni aucune tâche restant",
        idle && c.running == 0 && c.submitted == c.finished,
        format!("{} ms, {} fils, {} tâches en cours", start.elapsed().as_millis(), c.threads, c.running),
    );
}
