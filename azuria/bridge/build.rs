//! Construit le module QML `Azuria` et le C++ du pont.
//!
//! Les fichiers QML et les polices vivent dans `azuria/ui/`, leur seule source. CXX-Qt 0.10 refuse un fichier hors du
//! crate : ils sont recopiés ici à la compilation (`bridge/qml/`, ignoré par git), seulement s'ils ont changé.

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};
use std::fs;
use std::path::{Path, PathBuf};

/// Fichiers QML déclarés singletons (`pragma Singleton` dans le fichier).
const SINGLETONS: &[&str] = &["Theme.qml"];

/// Recopie les fichiers de `from` qui portent l'extension `ext` dans `to`, et rend leurs chemins dans le crate.
fn mirror(from: &str, to: &str, ext: &str) -> Vec<PathBuf> {
    println!("cargo::rerun-if-changed={from}");
    fs::create_dir_all(to).expect("dossier du pont");
    let mut entries: Vec<PathBuf> = fs::read_dir(from)
        .unwrap_or_else(|e| panic!("{from} : {e}"))
        .map(|e| e.expect("entrée").path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .collect();
    entries.sort();
    let mut copied = Vec::new();
    for source in entries {
        let target = Path::new(to).join(source.file_name().expect("nom"));
        let content = fs::read(&source).expect("lecture");
        if fs::read(&target).ok().as_ref() != Some(&content) {
            fs::write(&target, content).expect("copie");
        }
        copied.push(target);
    }
    assert!(!copied.is_empty(), "aucun fichier .{ext} dans {from}");
    copied
}

fn main() {
    let qml: Vec<QmlFile> = mirror("../ui/qml", "qml", "qml")
        .into_iter()
        .map(|p| {
            let singleton = SINGLETONS.iter().any(|s| p.ends_with(s));
            QmlFile::from(p.to_string_lossy().replace('\\', "/")).singleton(singleton)
        })
        .collect();
    let fonts: Vec<String> =
        mirror("../ui/fonts", "qml/fonts", "ttf").iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect();

    // Autotest du pont : sa scène, sa sonde et le module Qt Test n'entrent que dans la version de test.
    let selftest = std::env::var_os("CARGO_FEATURE_SELFTEST").is_some();
    let mut qml = qml;
    let mut files = vec!["src/app_bridge.rs", "src/design.rs", "src/launcher.rs", "src/surface.rs"];
    if selftest {
        println!("cargo::rerun-if-changed=selftest");
        qml.push(QmlFile::from("selftest/BridgeTest.qml"));
        files.push("src/probe.rs");
    }
    let mut builder = CxxQtBuilder::new_qml_module(QmlModule::new("Azuria").qml_files(qml))
        .qt_module("Quick")
        .include_dir("include")
        .qrc_resources(fonts)
        .files(files);
    if selftest {
        builder = builder.qt_module("Test");
    }
    builder.build();
}
