// Point d'entrée de l'interface d'Azuria.
//
// Aucune fenêtre, aucune image au repos : le cadre est posé par Rust, sans Qt (`app/src/frame.rs`), et le premier panneau
// arrive au lot 1.7. Ce fichier prouve que le module QML est construit, chargé, et qu'il lit le pont.
import QtQml
import Azuria

QtObject {
    id: root

    readonly property AppBridge app: AppBridge {}

    Component.onCompleted: app.ready(app.version)
}
