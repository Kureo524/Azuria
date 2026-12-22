import QtQuick

// Base de tout élément de liste ou de menu : un seul endroit décide des états. Aucun fond au repos.
// Priorité : pressé, sélection au clavier, survol. La sélection a un filet clair : elle reste lisible sans la couleur.
Item {
    id: root
    property bool selected: false
    property bool source: false         // origine du satellite ouvert : l'attention est ailleurs, la trace reste discrète
    property bool enabledSlot: true
    property string forced: ""          // galerie : "hover", "pressed", "selected", "disabled"
    readonly property bool hovered: forced === "hover" || (forced === "" && hover.hovered && enabledSlot)
    readonly property bool pressed: forced === "pressed" || (forced === "" && tap.pressed && enabledSlot)
    readonly property bool chosen: forced === "selected" || (forced === "" && selected && !source)
    readonly property bool dimmed: forced === "disabled" || !enabledSlot
    default property alias content: holder.data
    signal tapped()
    signal entered()

    Rectangle {
        anchors.fill: parent
        radius: Theme.radius.control
        color: root.pressed ? Theme.color.state.pressed
             : root.chosen ? Theme.color.state.selected
             : root.source ? Theme.color.state.source
             : root.hovered ? Theme.color.state.hover
             : Qt.alpha(Theme.color.state.hover, 0)
        border.width: root.chosen ? Theme.stroke.width : 0
        border.color: Qt.alpha(Theme.color.state.focus, 0.45)
        Behavior on color { enabled: !Theme.instant; ColorAnimation { duration: Theme.ms.hover } }
    }
    Item { id: holder; anchors.fill: parent; opacity: root.dimmed ? 0.45 : 1 }

    HoverHandler { id: hover; onHoveredChanged: if (hovered) root.entered() }
    TapHandler { id: tap; enabled: root.enabledSlot && root.forced === ""; onTapped: root.tapped() }
}
