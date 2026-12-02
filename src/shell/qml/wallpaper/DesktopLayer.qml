import QtQuick
import Azuria.Native

// Fenêtre de bureau d'un écran (docs/plan-refonte.md, phase 3) : horloge et visualiseur, en option. Elle couvre
// seulement la bande du bas de l'écran, derrière les icônes (WorkerW), au-dessus du fond de Windows. Elle n'existe
// que si une option est cochée, et jamais pendant un jeu : on ne la masque jamais, on la détruit (une fenêtre
// rattachée à l'Explorateur, masquée puis remontrée, était replacée par Qt à sa façon).
QtObject {
    id: layer
    required property var modelData

    property date now: new Date()
    // Réveil à la minute pile : l'horloge ne redessine qu'une image par minute.
    property Timer minute: Timer {
        running: Shell.desktopClock
        interval: 60000 - (new Date().getSeconds() * 1000 + new Date().getMilliseconds())
        onTriggered: {
            layer.now = new Date()
            interval = 60000 - (layer.now.getSeconds() * 1000 + layer.now.getMilliseconds()) + 20
            restart()
        }
    }

    property Window win: Window {
        id: win
        screen: layer.modelData
        flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
        color: "transparent"
        title: "Azuria bureau"
        width: 1
        height: 1
        visible: true
        Component.onCompleted: Qt.callLater(() => Background.attachToDesktop(win, layer.modelData, Background.desktopBand))

        // La bande est déjà dans la zone utile (à l'intérieur du cadre, au-dessus de la barre des tâches).
        readonly property real inset: Tokens.spacing.xxl

        Column {
            visible: Shell.desktopClock
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.rightMargin: win.inset
            anchors.bottomMargin: win.inset
            spacing: 0

            Text {
                anchors.right: parent.right
                text: Qt.formatTime(layer.now, "HH:mm")
                color: Theme.primary
                font.family: Tokens.font.clock
                font.pixelSize: 96
                font.weight: Font.Medium
            }
            Text {
                anchors.right: parent.right
                text: layer.now.toLocaleDateString(Qt.locale(), "dddd d MMMM")
                color: Theme.onSurface
                font.family: Tokens.font.sans
                font.pixelSize: Tokens.font.titleMedium
            }
        }

        SpectrumBars {
            visible: Shell.desktopVisualiser
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.leftMargin: win.inset
            // L'horloge garde sa place à droite.
            anchors.rightMargin: Shell.desktopClock ? win.inset + 360 : win.inset
            anchors.bottomMargin: win.inset
            height: 140
            levels: Spectrum.levels
            color: Theme.primary
            opacity: 0.75
            spacing: 4
        }
    }

    Component.onDestruction: win.destroy()
}
