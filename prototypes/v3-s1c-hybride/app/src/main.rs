//! Scène de référence S1-b avec un cœur Rust et l'interface Qt Quick d'origine (CXX-Qt).
//!
//!   s1c-hybrid.exe                       Ctrl+Alt+Espace ouvre ou ferme ; Ctrl+Alt+F12 quitte
//!   s1c-hybrid.exe --translucent | --bench sortie.json | --pose satellite    comme s1b-qt.exe
//!   s1c-hybrid.exe --selftest sortie.json    autotest (version construite avec --features selftest)

#![windows_subsystem = "windows"]
#![warn(clippy::undocumented_unsafe_blocks)]

mod catalog_model;
mod guard;
#[cfg(feature = "selftest")]
mod selftest;
mod shell_bridge;
mod shim;

use cxx_qt::Threading;
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QByteArray, QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use s1c_platform::{Event, FrameStyle, Platform, pose, scenario};
use shim::ffi;
use std::error::Error;
use std::path::PathBuf;
use std::pin::Pin;

/// À côté de l'exécutable dans le paquet, sinon dans le dépôt.
fn shared_dir() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("shared")));
    beside.filter(|p| p.is_dir()).unwrap_or_else(|| env!("SCENE_SHARED_DIR").into())
}

fn run() -> Result<i32, Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let shared = shared_dir();
    let path = |p: &str| QString::from(shared.join(p).to_string_lossy().as_ref());

    ffi::prepare_qt();
    let mut app = QGuiApplication::new();
    for font in ["fonts/Inter-Regular.ttf", "fonts/Inter-Medium.ttf"] {
        if !ffi::add_font(&path(font)) {
            return Err(format!("police introuvable : {font}").into());
        }
    }
    let tokens = std::fs::read(shared.join("DESIGN_TOKENS.json"))?;
    let json: serde_json::Value = serde_json::from_slice(&tokens)?;
    catalog_model::install_catalog(s1c_core::Catalog::parse(&std::fs::read_to_string(shared.join("catalog.json"))?)?);

    // Ordre de destruction : le moteur QML d'abord (déclaré en dernier), puis les objets qu'il utilise, puis l'app.
    let mut catalog = catalog_model::qobject::new_catalog_model();
    let mut shell = shell_bridge::qobject::new_shell_bridge();
    let events = shell.pin_mut().qt_thread();
    let style = FrameStyle {
        thickness: json["frame"]["thickness"].as_f64().ok_or("jeton frame.thickness")? as f32,
        inner_radius: json["radius"]["window"].as_f64().ok_or("jeton radius.window")? as f32,
        fill: json["color"]["surface"]["obsidian"].as_str().ok_or("jeton color.surface.obsidian")?.into(),
    };
    let platform = Platform::start(style, move |event| {
        let _ = events.queue(move |shell| {
            let _ = guard::guard("événement Windows", || match event {
                Event::Toggle => shell.toggle_requested(),
                Event::Quit => ffi::quit_app(0),
            });
        });
    })?;
    let icons = QUrl::from_local_file(&path("icons/")).to_qstring();
    let translucent = args.iter().any(|a| a == "--translucent");
    shell.pin_mut().configure(translucent, &icons, platform.monitors.clone());

    let mut engine = QQmlApplicationEngine::new();
    if !ffi::set_context_json(engine.pin_mut(), &QString::from("Ds"), &QByteArray::from(&tokens[..])) {
        return Err("DESIGN_TOKENS.json illisible".into());
    }
    // SAFETY: `catalog` et `shell` sont déclarés avant `engine`, donc détruits après lui.
    unsafe {
        ffi::set_context_object(engine.pin_mut(), &QString::from("Catalog"), as_object(catalog.pin_mut()));
        ffi::set_context_object(engine.pin_mut(), &QString::from("Shell"), as_object(shell.pin_mut()));
    }

    #[cfg(feature = "selftest")]
    if let Some(out) = value("--selftest") {
        return selftest::run(app.pin_mut(), engine.pin_mut(), &out);
    }

    let window = ffi::load_window(engine.pin_mut(), &QString::from("Scene"), &QString::from("Launcher"));
    if window.is_null() {
        return Err("la scène QML ne se charge pas".into());
    }
    // SAFETY: fenêtre vérifiée, possédée par `engine`.
    unsafe { ffi::on_frame_swapped(window, shell_bridge::frame_swapped) };
    if args.iter().any(|a| a == "--quit-during-task") {
        // E4 : l'application s'arrête alors qu'une recherche de 10 s tourne.
        let _ = catalog.pin_mut().search_async(&QString::from("ne"), 10_000);
        shell.pin_mut().play(vec![(200, "open".into()), (200, "quit".into())], None);
    } else if let Some(out) = value("--async-check") {
        // E7 : le résultat asynchrone dans le binaire livré, pas seulement dans celui de l'autotest.
        let _ = catalog.pin_mut().search_async(&QString::from("ne"), 200);
        let model = catalog.pin_mut().qt_thread();
        s1c_core::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            let _ = model.queue(move |m| {
                let written =
                    guard::guard("async-check", || std::fs::write(&out, m.row_count(&Default::default()).to_string()));
                ffi::quit_app(if matches!(written, Ok(Ok(()))) { 0 } else { 1 });
            });
        });
    } else if let Some(out) = value("--bench") {
        shell.pin_mut().play(scenario(), Some(out));
    } else if let Some(name) = value("--pose") {
        shell.pin_mut().play(pose(&name), None);
    }
    Ok(app.pin_mut().exec())
}

fn as_object<T: Upcast<cxx_qt::QObject>>(object: Pin<&mut T>) -> *mut cxx_qt::QObject {
    // SAFETY: l'adresse est seulement transmise à Qt ; l'objet n'est jamais déplacé.
    let base: &mut cxx_qt::QObject = unsafe { Pin::into_inner_unchecked(object.upcast_pin()) };
    base
}

fn main() {
    let code = run().unwrap_or_else(|e| {
        eprintln!("s1c-hybrid : {e}");
        2
    });
    // Tous les objets sont détruits : plus aucun fil ne doit rester. Le code 3 le dirait.
    let idle = s1c_core::wait_idle(std::time::Duration::from_secs(2));
    std::process::exit(if code == 0 && !idle { 3 } else { code });
}
