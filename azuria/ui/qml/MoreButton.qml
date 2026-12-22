import QtQuick

// Trois points d'un résultat. Petit dessin, zone cliquable confortable. Le clic est reçu par le résultat (Slot.route) :
// ce bouton n'a pas de gestionnaire de clic à lui, pour qu'un clic ne lance jamais aussi le résultat.
Item {
    id: root
    property bool strong: false
    property string label: ""
    property bool forcedHover: false    // planche : survol simulé
    readonly property alias hint: hint
    property bool away: false           // les points sont partis former le satellite : plus d'infobulle
    readonly property real dot: 3
    readonly property real step: 6
    readonly property real drawnWidth: dot + 2 * step
    readonly property bool hovered: hover.hovered
    signal tapped()

    width: Theme.control.minHit; height: Theme.control.minHit
    Accessible.role: Accessible.Button
    Accessible.name: "Actions pour " + label
    Accessible.onPressAction: root.tapped()

    Rectangle {
        anchors.fill: parent
        radius: Theme.radius.control
        color: Qt.alpha(Theme.color.text.primary, hover.hovered ? 0.08 : 0)
        Behavior on color { enabled: !Theme.instant; ColorAnimation { duration: Theme.ms.hover } }
    }
    Repeater {
        model: 3
        Rectangle {
            required property int index
            x: (root.width - root.drawnWidth) / 2 + index * root.step
            y: (root.height - height) / 2
            width: root.dot; height: root.dot; radius: root.dot / 2
            color: root.strong || hover.hovered ? Theme.color.text.primary : Theme.color.text.secondary
        }
    }
    HoverHandler { id: hover }
    Hint { id: hint; target: root; text: "Actions"; show: (hover.hovered || root.forcedHover) && root.visible && !root.away }
}
