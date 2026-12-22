//! Construit le module QML `Azuria` et le C++ du pont.
//!
//! Les fichiers QML vivent dans `azuria/ui/qml/`, leur seule source. CXX-Qt 0.10 refuse un fichier QML hors du crate :
//! ils sont recopiés ici à la compilation (`bridge/qml/`, ignoré par git), seulement s'ils ont changé.

use cxx_qt_build::{CxxQtBuilder, QmlModule};
use std::fs;
use std::path::Path;

fn main() {
    let source = Path::new("../ui/qml");
    println!("cargo::rerun-if-changed={}", source.display());
    fs::create_dir_all("qml").expect("dossier qml du pont");
    let mut files = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(source).expect("azuria/ui/qml").map(|e| e.expect("entrée").path()).collect();
    entries.sort();
    for from in entries.into_iter().filter(|p| p.extension().is_some_and(|e| e == "qml")) {
        let name = from.file_name().expect("nom").to_string_lossy().into_owned();
        let to = format!("qml/{name}");
        let content = fs::read(&from).expect("lecture du QML");
        if fs::read(&to).ok().as_ref() != Some(&content) {
            fs::write(&to, content).expect("copie du QML");
        }
        files.push(to);
    }
    assert!(!files.is_empty(), "aucun fichier QML dans azuria/ui/qml");

    CxxQtBuilder::new_qml_module(QmlModule::new("Azuria").qml_files(files))
        .qt_module("Quick")
        .files(["src/app_bridge.rs"])
        .build();
}
