// Point d'entrée de l'interface d'Azuria.
//
// Le socle (lot 1.1) ne dessine rien : aucune fenêtre, aucune image au repos. Il prouve seulement que le module QML
// est construit, chargé, et qu'il lit le pont. Le cadre arrive au lot 1.4, les composants au lot 1.3.
import QtQml
import Azuria

QtObject {
    id: root

    readonly property AppBridge app: AppBridge {}

    Component.onCompleted: app.ready(app.version)
}
