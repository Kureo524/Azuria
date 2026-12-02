import QtQuick
import Azuria.Native

// Bouton icône M3 (40 px) : « standard », « tonal » (secondaryContainer) ou « filled » (primary).
Item {
    id: button
    property string icon
    property string variant: "standard"
    property bool selected: false
    signal clicked()

    implicitWidth: 40
    implicitHeight: 40

    readonly property color container: variant === "filled" ? Theme.primary
                                     : variant === "tonal" ? Theme.secondaryContainer : "transparent"
    readonly property color content: variant === "filled" ? Theme.onPrimary
                                   : variant === "tonal" ? Theme.onSecondaryContainer
                                   : selected ? Theme.primary : Theme.onSurfaceVariant

    Rectangle {
        anchors.fill: parent
        radius: height / 2
        color: button.container
    }
    Icon {
        anchors.centerIn: parent
        name: button.icon
        color: button.content
        fill: button.selected || button.variant !== "standard" ? 1 : 0
        size: 24
    }
    StateLayer {
        radius: height / 2
        tint: button.content
        onClicked: button.clicked()
    }
}
