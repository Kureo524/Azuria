import QtQuick
import QtQuick.Effects

// Surface indépendante du cadre : mate, un filet discret, une ombre courte pour la détacher du fond. Aucune lueur.
Item {
    id: root
    property real radius: Theme.radius.panel
    property real lift: 1               // 0 : pas d'ombre ni de filet (naissance du satellite)

    RectangularShadow {
        anchors.fill: parent
        radius: root.radius
        blur: Theme.shadow.blur
        offset.y: Theme.shadow.offset
        color: Qt.alpha(Theme.shadow.color, Theme.shadow.opacity * root.lift)
    }
    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: Theme.role.floating
        border.width: Theme.stroke.width
        border.color: Qt.alpha(Theme.stroke.hairline, 0.8 * root.lift)
    }
}
