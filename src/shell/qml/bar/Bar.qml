import QtQuick
import Azuria.Native

// La barre verticale (docs/plan-refonte.md, phase 4 ; docs/da.md §8), à gauche de l'écran principal. Son fond est
// le bord gauche du cadre, élargi et dessiné par le compositeur (FrameService) : cette fenêtre ne dessine que le
// contenu, sur fond transparent. De haut en bas : logo, bureaux, fenêtre active, horloge, icônes d'état,
// alimentation. La zone de notification et les popouts viennent dans les PR suivantes de la phase 4.
Window {
    id: win

    required property var targetScreen
    readonly property real pad: Frames.thickness       // le cadre, en haut et en bas

    screen: targetScreen
    width: Frames.barWidth
    height: targetScreen.height
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    title: "Azuria barre"
    visible: !Frames.suspended

    function place() { if (visible) Frames.placeBar(win, targetScreen) }
    Component.onCompleted: Qt.callLater(place)
    onVisibleChanged: Qt.callLater(place)
    onWidthChanged: Qt.callLater(place)
    Connections {
        target: win.targetScreen
        function onHeightChanged() { Qt.callLater(win.place) }
        function onVirtualYChanged() { Qt.callLater(win.place) }
    }

    property date now: new Date()
    // Réveil à la minute pile : l'horloge ne redessine qu'une image par minute.
    Timer {
        running: true
        interval: 60000 - (new Date().getSeconds() * 1000 + new Date().getMilliseconds())
        onTriggered: {
            win.now = new Date()
            interval = 60000 - (win.now.getSeconds() * 1000 + win.now.getMilliseconds()) + 20
            restart()
        }
    }

    // Haut : logo, bureaux, fenêtre active.
    Column {
        id: topPart
        y: win.pad + Tokens.spacing.sm
        width: parent.width
        spacing: Tokens.spacing.md

        IconButton {
            anchors.horizontalCenter: parent.horizontalCenter
            icon: "water_drop"          // logo provisoire
            variant: "standard"
            selected: true
            onClicked: Frames.toggle("launcher")
        }

        Workspaces {
            id: workspaces
            anchors.horizontalCenter: parent.horizontalCenter
        }

        // Fenêtre active : icône, puis titre vertical tronqué.
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: Tokens.spacing.sm
            visible: Windows.activeId !== ""

            Image {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 22
                height: 22
                sourceSize: Qt.size(44, 44)
                source: Windows.activeId !== "" ? "image://appicon/" + Windows.activeId : ""
                cache: false
                smooth: true
            }
            Item {
                anchors.horizontalCenter: parent.horizontalCenter
                width: titleText.height
                height: Math.min(titleText.implicitWidth, win.titleMax)
                Text {
                    id: titleText
                    anchors.centerIn: parent
                    width: parent.height
                    rotation: 90
                    text: Windows.activeTitle
                    elide: Text.ElideRight
                    color: Theme.onSurfaceVariant
                    font.family: Tokens.font.sans
                    font.pixelSize: Tokens.font.labelMedium
                }
            }
        }
    }

    // Place laissée au titre : du dessous de l'icône de la fenêtre active jusqu'au bloc du bas (logo 40, bureaux,
    // icône 22, espacements). Calculée sans dépendre du titre lui-même.
    readonly property real titleMax: Math.max(0, bottomPart.y - topPart.y - 40 - workspaces.height - 22
                                                 - 2 * Tokens.spacing.md - Tokens.spacing.sm - Tokens.spacing.lg)

    // Bas : horloge en colonne, icônes d'état, alimentation.
    Column {
        id: bottomPart
        anchors.bottom: parent.bottom
        anchors.bottomMargin: win.pad + Tokens.spacing.sm
        width: parent.width
        spacing: Tokens.spacing.md

        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: -4
            Repeater {
                model: [Qt.formatTime(win.now, "HH"), Qt.formatTime(win.now, "mm")]
                Text {
                    required property string modelData
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: modelData
                    color: Theme.onSurface
                    font.family: Tokens.font.clock
                    font.pixelSize: Tokens.font.titleMedium
                    font.weight: Font.Medium
                }
            }
        }

        StatusIcons {
            width: parent.width
        }

        IconButton {
            anchors.horizontalCenter: parent.horizontalCenter
            icon: "power_settings_new"
            onClicked: Frames.toggle("session")
        }
    }
}
