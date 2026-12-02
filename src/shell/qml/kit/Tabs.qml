import QtQuick
import Azuria.Native

// Onglets M3 avec icône et libellé ; l'indicateur glisse avec le ressort spatialFast.
Item {
    id: tabs
    property var model: []           // [{ icon, label }]
    property int currentIndex: 0
    signal activated(int index)

    implicitHeight: 64

    readonly property real slot: width / Math.max(1, repeater.count)

    Row {
        anchors.fill: parent
        Repeater {
            id: repeater
            model: tabs.model
            delegate: Item {
                required property var modelData
                required property int index
                readonly property bool current: index === tabs.currentIndex
                width: tabs.slot
                height: tabs.height

                Column {
                    anchors.centerIn: parent
                    spacing: 4
                    Icon {
                        anchors.horizontalCenter: parent.horizontalCenter
                        name: modelData.icon
                        fill: current ? 1 : 0
                        color: current ? Theme.primary : Theme.onSurfaceVariant
                        size: 22
                    }
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: modelData.label
                        color: current ? Theme.primary : Theme.onSurfaceVariant
                        font.pixelSize: Tokens.font.labelMedium
                        font.weight: Font.Medium
                    }
                }
                StateLayer {
                    tint: Theme.primary
                    onClicked: {
                        tabs.currentIndex = index
                        tabs.activated(index)
                    }
                }
            }
        }
    }

    // Séparateur, puis indicateur arrondi en haut sous l'onglet courant.
    Rectangle {
        anchors.bottom: parent.bottom
        width: parent.width
        height: 1
        color: Theme.surfaceContainerHighest
    }
    Rectangle {
        height: 3
        width: Math.max(24, tabs.slot * 0.4)
        y: tabs.height - height
        x: tabs.slot * tabs.currentIndex + (tabs.slot - width) / 2
        topLeftRadius: 3
        topRightRadius: 3
        color: Theme.primary
        Behavior on x { NumberAnimation { duration: Motion.duration("spatialFast"); easing: Motion.spring("spatialFast") } }
    }
}
