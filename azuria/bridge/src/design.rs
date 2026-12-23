//! `DesignSystem` : les jetons vus par l'interface, et les outils de la planche de rendu.
//!
//! Singleton QML. `Theme.qml` lit `DesignSystem.tokens` (le texte JSON de `ui/tokens.json`, déjà validé par
//! `azuria_core::tokens`) ; aucun composant n'écrit de valeur en dur. En retouche (`--tokens fichier.json`), un fil
//! surveille le fichier et pousse chaque version valide ; une version invalide ne casse rien : l'erreur s'affiche et
//! les valeurs précédentes restent. Sans fichier surveillé, rien ne tourne au repos.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QString, tokens, READ, NOTIFY)]
        #[qproperty(QString, error, READ, NOTIFY)]
        #[qproperty(QString, mode, READ, CONSTANT)]
        #[qproperty(QString, out_dir, cxx_name = "outDir", READ, CONSTANT)]
        #[qproperty(i32, render_width, cxx_name = "renderWidth", READ, CONSTANT)]
        #[qproperty(i32, render_height, cxx_name = "renderHeight", READ, CONSTANT)]
        type DesignSystem = super::DesignSystemRust;

        /// Taille de l'image, puis part des pixels proches de la couleur attendue, pour chaque zone. `probes` : JSON
        /// `{"width", "height", "zones": [{"name", "x", "y", "w", "h", "color", "min"}]}` en pixels de l'image.
        /// Rend `[{"name", "ok", "detail"}]`.
        #[qinvokable]
        fn probe(self: &DesignSystem, image: &QString, probes: &QString) -> QString;

        /// Fin de la planche : les contrôles de chaque pose, `{"pose": [{"name", "ok", "detail"}]}`.
        #[qinvokable]
        fn finish(self: &DesignSystem, checks: &QString);

        /// Appelé par `Scene.qml` dès qu'elle est créée : sans cet appel, Rust ne lance pas la boucle d'événements (une
        /// scène qui ne se charge pas ne laisse pas un processus sans fenêtre).
        #[qinvokable]
        fn loaded(self: &DesignSystem);
    }

    impl cxx_qt::Threading for DesignSystem {}
    impl cxx_qt::Initialize for DesignSystem {}
}

use azuria_core::tokens::{Rgb, Tokens};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QImage, QString};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Ce que l'interface doit montrer, posé par `crate::scene` ou `crate::render` avant le chargement du QML.
#[derive(Debug, Clone, Default)]
pub(crate) struct Setup {
    pub tokens: String,
    pub watch: Option<PathBuf>,
    pub mode: &'static str,
    pub out_dir: String,
    pub size: (i32, i32),
}

static SETUP: Mutex<Option<Setup>> = Mutex::new(None);
static FINISHED: Mutex<Option<String>> = Mutex::new(None);
static LOADED: Mutex<bool> = Mutex::new(false);

pub(crate) fn prepare(setup: Setup) {
    if let Ok(mut slot) = SETUP.lock() {
        *slot = Some(setup);
    }
    if let Ok(mut done) = FINISHED.lock() {
        *done = None;
    }
    if let Ok(mut loaded) = LOADED.lock() {
        *loaded = false;
    }
}

/// Vrai si la scène s'est créée depuis le dernier `prepare`.
pub(crate) fn loaded() -> bool {
    LOADED.lock().map(|l| *l).unwrap_or(false)
}

/// Contrôles rendus par la planche, si elle est allée au bout.
pub(crate) fn finished() -> Option<String> {
    FINISHED.lock().map(|f| f.clone()).unwrap_or(None)
}

pub struct DesignSystemRust {
    tokens: QString,
    error: QString,
    mode: QString,
    out_dir: QString,
    render_width: i32,
    render_height: i32,
    watch: Option<PathBuf>,
}

impl Default for DesignSystemRust {
    fn default() -> Self {
        let setup = SETUP.lock().ok().and_then(|s| s.clone()).unwrap_or_default();
        Self {
            tokens: QString::from(setup.tokens.as_str()),
            error: QString::default(),
            mode: QString::from(setup.mode),
            out_dir: QString::from(setup.out_dir.as_str()),
            render_width: setup.size.0,
            render_height: setup.size.1,
            watch: setup.watch,
        }
    }
}

impl cxx_qt::Initialize for qobject::DesignSystem {
    fn initialize(self: Pin<&mut Self>) {
        let _ = crate::guard::guard("DesignSystem.initialize", move || start_watch(self));
    }
}

/// Lance le fil de retouche si un fichier de jetons est surveillé (`--tokens`). Sinon, rien ne tourne.
fn start_watch(object: Pin<&mut qobject::DesignSystem>) {
    {
        let Some(path) = object.rust().watch.clone() else { return };
        let thread = object.qt_thread();
        // Fil de retouche : lit le fichier à chaque changement de date. Un sondage plutôt qu'une notification : il survit
        // à l'enregistrement atomique des éditeurs (fichier remplacé). Il se termine au premier changement qui suit la
        // destruction de l'objet (`queue` échoue), ou avec le processus.
        let spawned = std::thread::Builder::new().name("azuria-retouche".into()).spawn(move || {
            let stamp = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            let mut seen: Option<SystemTime> = stamp(&path);
            loop {
                std::thread::sleep(Duration::from_millis(150));
                let now = stamp(&path);
                if now == seen {
                    continue;
                }
                seen = now;
                let update = match std::fs::read_to_string(&path) {
                    Ok(text) => Tokens::parse(&text).map(|t| t.text().to_owned()),
                    Err(e) => Err(format!("{} : {e}", path.display())),
                };
                let queued = thread.queue(move |mut object| {
                    let _ = crate::guard::guard("DesignSystem.reload", || match update {
                        Ok(text) => {
                            object.as_mut().rust_mut().error = QString::default();
                            object.as_mut().rust_mut().tokens = QString::from(text.as_str());
                            object.as_mut().error_changed();
                            object.as_mut().tokens_changed();
                        }
                        Err(message) => {
                            object.as_mut().rust_mut().error = QString::from(message.as_str());
                            object.as_mut().error_changed();
                        }
                    });
                });
                if queued.is_err() {
                    return;
                }
            }
        });
        if let Err(e) = spawned {
            eprintln!("azuria: retouche en direct indisponible : {e}");
        }
    }
}

impl qobject::DesignSystem {
    fn probe(&self, image: &QString, probes: &QString) -> QString {
        let result = crate::guard::guard("DesignSystem.probe", || probe(&image.to_string(), &probes.to_string()));
        let value = result.unwrap_or_else(|e| json!([{"name": "pixels", "ok": false, "detail": e}]));
        QString::from(value.to_string().as_str())
    }

    fn loaded(&self) {
        let _ = crate::guard::guard("DesignSystem.loaded", || {
            if let Ok(mut loaded) = LOADED.lock() {
                *loaded = true;
            }
        });
    }

    fn finish(&self, checks: &QString) {
        let _ = crate::guard::guard("DesignSystem.finish", || {
            if let Ok(mut done) = FINISHED.lock() {
                *done = Some(checks.to_string());
            }
        });
    }
}

/// Ce qui est vraiment dessiné, pas seulement ce qui est calculé : lit l'image PNG écrite par la scène et la mesure.
fn probe(path: &str, request: &str) -> Value {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return fail(format!("image illisible : {e}")),
    };
    match QImage::from_data(&bytes, Some("PNG")) {
        Some(image) => measure(&image, request),
        None => fail("PNG invalide".into()),
    }
}

fn fail(detail: String) -> Value {
    json!([{"name": "pixels", "ok": false, "detail": detail}])
}

/// Taille de l'image, puis, pour chaque zone, la part des pixels proches de la couleur attendue (écart total des trois
/// canaux ≤ 24). Une zone sans `min`, sans couleur lisible ou hors de l'image est un échec, jamais un succès par défaut.
fn measure(image: &QImage, request: &str) -> Value {
    let Ok(request) = serde_json::from_str::<Value>(request) else { return fail("zones illisibles".into()) };
    let (width, height) = (image.width(), image.height());
    let expected = (request["width"].as_i64().unwrap_or(0), request["height"].as_i64().unwrap_or(0));
    let size = json!({
        "name": "taille de l'image",
        "ok": expected == (i64::from(width), i64::from(height)),
        "detail": format!("attendu {}×{}, obtenu {width}×{height}", expected.0, expected.1),
    });
    let zones = request["zones"].as_array().cloned().unwrap_or_default();
    let results = zones.iter().map(|p| {
        let name = format!("pixels : {}", p["name"].as_str().unwrap_or("?"));
        let number = |k: &str| p[k].as_f64().filter(|v| v.is_finite());
        let (Some(x), Some(y), Some(min)) = (number("x"), number("y"), number("min")) else {
            return json!({"name": name, "ok": false, "detail": "zone incomplète (x, y et min sont obligatoires)"});
        };
        let (w, h) = (number("w").unwrap_or(1.0).max(1.0), number("h").unwrap_or(1.0).max(1.0));
        let Some(want) = p["color"].as_str().and_then(Rgb::parse) else {
            return json!({"name": name, "ok": false, "detail": "couleur illisible"});
        };
        let (x0, y0) = ((x.round() as i32).max(0), (y.round() as i32).max(0));
        let (x1, y1) = (((x + w).round() as i32).min(width), ((y + h).round() as i32).min(height));
        let (mut hits, mut total) = (0u32, 0u32);
        for py in y0..y1 {
            for px in x0..x1 {
                let c = image.pixel_color(px, py);
                let distance = (c.red() - i32::from(want.0)).abs()
                    + (c.green() - i32::from(want.1)).abs()
                    + (c.blue() - i32::from(want.2)).abs();
                hits += u32::from(distance <= 24);
                total += 1;
            }
        }
        if total == 0 {
            return json!({"name": name, "ok": false, "detail": "zone hors de l'image"});
        }
        let share = f64::from(hits) / f64::from(total);
        json!({"name": name, "ok": share >= min, "detail": format!("{share:.3} ≥ {min}")})
    });
    Value::Array(std::iter::once(size).chain(results).collect())
}

#[cfg(test)]
mod tests {
    use super::measure;
    use cxx_qt_lib::{QColor, QImage, QImageFormat};
    use serde_json::Value;

    /// Image 10 × 10 noire, avec un carré blanc de 4 × 4 en (2, 2).
    fn image() -> QImage {
        let mut image = QImage::from_width_height_and_format(10, 10, QImageFormat::Format_RGB32);
        image.fill(&QColor::from_rgb(0, 0, 0));
        for y in 2..6 {
            for x in 2..6 {
                image.set_pixel_color(x, y, &QColor::from_rgb(255, 255, 255));
            }
        }
        image
    }

    fn run(zones: &str) -> Vec<Value> {
        let request = format!(r#"{{"width": 10, "height": 10, "zones": {zones}}}"#);
        measure(&image(), &request).as_array().unwrap().clone()
    }

    #[test]
    fn the_size_and_a_drawn_zone_are_measured() {
        let r = run(r##"[{"name": "carré", "x": 2, "y": 2, "w": 4, "h": 4, "color": "#ffffff", "min": 1}]"##);
        assert_eq!(r[0]["ok"], true, "{:?}", r[0]);
        assert_eq!(r[1]["ok"], true, "{:?}", r[1]);
        assert_eq!(r[1]["detail"], "1.000 ≥ 1");
    }

    #[test]
    fn a_partly_drawn_zone_gives_its_share() {
        let r = run(r##"[{"name": "moitié", "x": 0, "y": 2, "w": 4, "h": 4, "color": "#FFFFFF", "min": 0.6}]"##);
        assert_eq!(r[1]["ok"], false);
        assert_eq!(r[1]["detail"], "0.500 ≥ 0.6");
    }

    #[test]
    fn missing_min_outside_zone_and_alpha_colour_fail() {
        let r = run(r##"[{"name": "sans min", "x": 2, "y": 2, "color": "#ffffff"},
                {"name": "dehors", "x": 20, "y": 20, "color": "#ffffff", "min": 0},
                {"name": "alpha", "x": 2, "y": 2, "color": "#80ffffff", "min": 0}]"##);
        assert!(r[1..].iter().all(|c| c["ok"] == false), "{r:?}");
        assert_eq!(r[2]["detail"], "zone hors de l'image");
    }

    #[test]
    fn a_wrong_size_is_reported() {
        let r = measure(&image(), r#"{"width": 20, "height": 10, "zones": []}"#);
        assert_eq!(r[0]["ok"], false);
    }
}
