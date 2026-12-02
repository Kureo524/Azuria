import QtQuick
import Azuria.Native

// Couche d'état M3 : voile de la couleur du contenu au survol (8 %) et à l'appui (10 %). Se pose dans un élément et
// en reprend la forme (`radius`).
MouseArea {
    id: area
    property color tint: Theme.onSurface
    property real radius: 0

    anchors.fill: parent
    hoverEnabled: enabled
    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor

    Rectangle {
        anchors.fill: parent
        radius: area.radius
        color: area.tint
        opacity: area.pressed ? Tokens.statePressed : area.containsMouse ? Tokens.stateHover : 0
        Behavior on opacity { NumberAnimation { duration: Tokens.duration.short2 } }
    }
}
