import QtQuick

// Base de tout élément de liste ou de menu : un seul endroit décide des états. Aucun fond au repos.
// Priorité : pressé, sélection au clavier, survol. La sélection a un filet opaque (au moins 3:1 sur le panneau et sur
// son propre fond, vérifié par le cœur) : elle reste lisible sans la couleur.
Item {
    id: root
    property bool selected: false
    property bool source: false         // origine du satellite ouvert : l'attention est ailleurs, la trace reste discrète
    property bool enabledSlot: true
    property string forced: ""          // planche : "hover", "pressed", "selected", "disabled"
    // Un seul gestionnaire de clic par élément : un enfant cliquable (les trois points) se déclare ici, au lieu d'avoir
    // le sien, pour qu'un clic ne déclenche jamais deux actions. Rend vrai si le clic lui revient.
    property var route: null
    readonly property bool hovered: forced === "hover" || (forced === "" && hover.hovered && enabledSlot)
    readonly property bool pressed: forced === "pressed" || (forced === "" && tap.pressed && enabledSlot)
    readonly property bool chosen: forced === "selected" || (forced === "" && selected && !source)
    readonly property bool dimmed: forced === "disabled" || !enabledSlot
    default property alias content: holder.data
    signal tapped()
    signal entered()

    // Clic à la position `point` (coordonnées de l'élément) : vers l'enfant qui le réclame, sinon vers l'élément.
    function click(point) {
        if (!(route && route(point)))
            tapped()
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radius.control
        color: root.pressed ? Theme.color.state.pressed
             : root.chosen ? Theme.color.state.selected
             : root.source ? Theme.color.state.source
             : root.hovered ? Theme.color.state.hover
             : Qt.alpha(Theme.color.state.hover, 0)
        border.width: root.chosen ? Theme.stroke.width : 0
        border.color: Theme.color.state.focusRing
        Behavior on color { enabled: !Theme.instant; ColorAnimation { duration: root.chosen ? Theme.ms.selection : Theme.ms.hover } }
    }
    Item { id: holder; anchors.fill: parent; opacity: root.dimmed ? 0.45 : 1 }

    HoverHandler { id: hover; onHoveredChanged: if (hovered) root.entered() }
    TapHandler { id: tap; enabled: root.enabledSlot && root.forced === ""; onTapped: (point) => root.click(point.position) }
}
