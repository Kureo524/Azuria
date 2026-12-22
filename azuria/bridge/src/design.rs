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

pub(crate) fn prepare(setup: Setup) {
    if let Ok(mut slot) = SETUP.lock() {
        *slot = Some(setup);
    }
    if let Ok(mut done) = FINISHED.lock() {
        *done = None;
    }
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
        let Some(path) = self.rust().watch.clone() else { return };
        let thread = self.qt_thread();
        // Fil de retouche : lit le fichier à chaque changement de date. S'arrête quand l'objet n'existe plus.
        std::thread::spawn(move || {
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
                    crate::guard::guard("DesignSystem.reload", || match update {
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
    }
}

impl qobject::DesignSystem {
    fn probe(&self, image: &QString, probes: &QString) -> QString {
        let result = crate::guard::guard("DesignSystem.probe", || probe(&image.to_string(), &probes.to_string()));
        let value = result.unwrap_or_else(|| json!([{"name": "pixels", "ok": false, "detail": "panique dans probe"}]));
        QString::from(value.to_string().as_str())
    }

    fn finish(&self, checks: &QString) {
        crate::guard::guard("DesignSystem.finish", || {
            if let Ok(mut done) = FINISHED.lock() {
                *done = Some(checks.to_string());
            }
        });
    }
}

/// Ce qui est vraiment dessiné, pas seulement ce qui est calculé : chaque zone doit contenir assez de pixels proches de
/// la couleur attendue (écart total des trois canaux ≤ 24).
fn probe(path: &str, probes: &str) -> Value {
    let fail = |detail: String| json!([{"name": "pixels", "ok": false, "detail": detail}]);
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return fail(format!("image illisible : {e}")),
    };
    let Some(image) = QImage::from_data(&bytes, Some("PNG")) else { return fail("PNG invalide".into()) };
    let Ok(request) = serde_json::from_str::<Value>(probes) else { return fail("zones illisibles".into()) };
    let (width, height) = (image.width(), image.height());
    let expected = (request["width"].as_i64().unwrap_or(0), request["height"].as_i64().unwrap_or(0));
    let size = json!({
        "name": "taille de l'image",
        "ok": expected == (i64::from(width), i64::from(height)),
        "detail": format!("attendu {}×{}, obtenu {width}×{height}", expected.0, expected.1),
    });
    let zones = request["zones"].as_array().cloned().unwrap_or_default();
    let results = zones.iter().map(|p| {
        let name = p["name"].as_str().unwrap_or("?");
        let number = |k: &str| p[k].as_f64().unwrap_or(0.0);
        let (x0, y0) = (number("x").round().max(0.0) as i32, number("y").round().max(0.0) as i32);
        let x1 = ((number("x") + number("w").max(1.0)).round() as i32).min(width);
        let y1 = ((number("y") + number("h").max(1.0)).round() as i32).min(height);
        let Some(want) = p["color"].as_str().and_then(Rgb::parse) else {
            return json!({"name": format!("pixels : {name}"), "ok": false, "detail": "couleur illisible"});
        };
        let (mut hits, mut total) = (0u32, 0u32);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = image.pixel_color(x, y);
                let distance = (c.red() - i32::from(want.0)).abs()
                    + (c.green() - i32::from(want.1)).abs()
                    + (c.blue() - i32::from(want.2)).abs();
                hits += u32::from(distance <= 24);
                total += 1;
            }
        }
        let share = if total == 0 { 0.0 } else { f64::from(hits) / f64::from(total) };
        let min = number("min");
        json!({"name": format!("pixels : {name}"), "ok": total > 0 && share >= min, "detail": format!("{share:.3} ≥ {min}")})
    });
    Value::Array(std::iter::once(size).chain(results).collect())
}
