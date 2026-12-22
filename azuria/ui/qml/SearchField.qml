import QtQuick

// Recherche : la loupe est sur l'axe des icônes, le texte sur celui des noms. Pas de boîte : le focus se lit au curseur
// et à la loupe qui s'éclaire. « Commandes » n'existe qu'à vide.
Item {
    id: root
    property alias text: input.text
    property alias input: input
    readonly property alias loupe: loupe
    signal moved(int delta)
    signal accepted()
    signal escaped()
    signal actionsRequested()

    height: Theme.control.searchHeight

    Glyph {
        id: loupe
        name: "search"
        size: Theme.control.searchIcon
        x: Theme.iconAxis - width / 2
        anchors.verticalCenter: parent.verticalCenter
        color: input.activeFocus ? Theme.color.text.primary : Theme.color.text.secondary
    }
    TextInput {
        id: input
        x: Theme.textEdge
        width: (trailing.x - Theme.space(3)) - x
        anchors.verticalCenter: parent.verticalCenter
        color: Theme.color.text.primary
        selectionColor: Theme.color.state.selected
        selectedTextColor: Theme.color.text.primary
        font { family: Theme.type.family; pixelSize: Theme.type.body.size }
        renderType: Text.NativeRendering
        selectByMouse: true
        clip: true
        focus: true
        cursorDelegate: Rectangle {
            width: 1.5; radius: 0.75
            color: Theme.color.accent.primary
            visible: input.cursorVisible
        }
        Accessible.role: Accessible.EditableText
        Accessible.name: "Rechercher"
        Keys.onUpPressed: root.moved(-1)
        Keys.onDownPressed: root.moved(1)
        Keys.onReturnPressed: root.accepted()
        Keys.onEnterPressed: root.accepted()
        Keys.onEscapePressed: root.escaped()
        Keys.onPressed: (e) => {
            if (e.key === Qt.Key_Menu || (e.key === Qt.Key_F10 && (e.modifiers & Qt.ShiftModifier))) {
                root.actionsRequested()
                e.accepted = true
            }
        }
    }
    Label {
        x: Theme.textEdge
        anchors.verticalCenter: parent.verticalCenter
        visible: !input.text
        tone: "secondary"
        text: "Rechercher"
    }
    Item {
        id: trailing
        width: input.text ? Theme.control.minHit : hint.implicitWidth
        height: Theme.control.minHit
        x: parent.width - Theme.edge - width + (input.text ? (width - clear.width) / 2 : 0)
        anchors.verticalCenter: parent.verticalCenter
        Accessible.role: Accessible.Button
        Accessible.name: input.text ? "Effacer la recherche" : "Commandes"

        Label {
            id: hint
            anchors.verticalCenter: parent.verticalCenter
            visible: !input.text
            role: "description"
            tone: over.hovered ? "primary" : "secondary"
            text: "› Commandes"
        }
        Glyph {
            id: clear
            anchors.centerIn: parent
            visible: input.text.length > 0
            name: "clear"
            color: over.hovered ? Theme.color.text.primary : Theme.color.text.secondary
        }
        HoverHandler { id: over }
        Hint { target: trailing; text: input.text ? "Effacer la recherche" : "Commandes (touche >)"; show: over.hovered && root.visible }
        TapHandler { onTapped: { input.text = input.text ? "" : ">"; input.forceActiveFocus() } }
    }
}
