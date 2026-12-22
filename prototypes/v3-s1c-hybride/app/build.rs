use cxx_qt_build::{CxxQtBuilder, QmlModule};

/// Les fichiers QML sont ceux de S1-b, sans modification. CXX-Qt exige qu'ils soient dans la crate : copiés ici à la
/// compilation (`qml/scene/`, ignoré par git), leur source unique reste `v3-s1b-scene/qt/qml`.
const QML: [&str; 5] = ["Launcher", "Entry", "SearchField", "Satellite", "Spring"];

fn main() {
    let shared = std::path::absolute("../../v3-s1b-scene/shared").expect("dossier shared");
    println!("cargo::rustc-env=SCENE_SHARED_DIR={}", shared.display());
    std::fs::create_dir_all("qml/scene").expect("qml/scene");
    let copy = |name: &&str| {
        let (from, to) = (format!("../../v3-s1b-scene/qt/qml/{name}.qml"), format!("qml/scene/{name}.qml"));
        println!("cargo::rerun-if-changed={from}");
        let source = std::fs::read(&from).expect("QML de S1-b");
        if std::fs::read(&to).ok().as_ref() != Some(&source) {
            std::fs::write(&to, source).expect("copie du QML");
        }
        to
    };
    let mut files: Vec<String> = QML.iter().map(copy).collect();
    let selftest = std::env::var_os("CARGO_FEATURE_SELFTEST").is_some();
    if selftest {
        files.push("qml/SelfTest.qml".into());
    }
    let mut builder = CxxQtBuilder::new_qml_module(QmlModule::new("Scene").qml_files(files))
        .qt_module("Quick")
        .files(["src/catalog_model.rs", "src/shell_bridge.rs", "src/shim.rs"])
        .cpp_file("src/shim.cpp");
    if selftest {
        builder = builder.qt_module("Test").files(["src/selftest.rs"]).cpp_file("src/selftest.cpp");
    }
    builder.build();
}
