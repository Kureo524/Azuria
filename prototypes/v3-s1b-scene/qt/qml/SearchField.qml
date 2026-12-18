import QtQuick
import QtQuick.Shapes

// Champ de recherche : loupe intégrée, 16 DIP entre loupe et texte, « › Commandes » à vide seulement, sans bordure
// individuelle. Le focus est rendu par une teinte claire.
Item {
    id: root
    property alias text: input.text
    property alias inputItem: input
    signal moveSelection(int delta)
    signal accepted()
    signal escapePressed()
    signal menuRequested()

    height: 52

    Rectangle {
        anchors.fill: parent
        radius: Ds.radius.control
        color: "transparent"
        border.width: 1
        border.color: Ds.color.state.focus
        opacity: input.activeFocus ? 0.35 : 0
        Behavior on opacity { NumberAnimation { duration: Ds.motionMs.selection } }
    }
    Shape {
        id: loupe
        x: 14; width: 16; height: 16
        anchors.verticalCenter: parent.verticalCenter
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: Ds.color.text.secondary
            strokeWidth: 1.5
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathAngleArc { centerX: 6.5; centerY: 6.5; radiusX: 5.5; radiusY: 5.5; startAngle: 0; sweepAngle: 360 }
            PathMove { x: 10.6; y: 10.6 }
            PathLine { x: 15; y: 15 }
        }
    }
    TextInput {
        id: input
        x: loupe.x + loupe.width + Ds.control.searchIconTextGap
        width: (commands.visible ? commands.x - 12 : root.width - 12) - x
        anchors.verticalCenter: parent.verticalCenter
        color: Ds.color.text.primary
        selectionColor: Ds.color.state.selected
        selectedTextColor: Ds.color.text.primary
        font { family: "Inter"; pixelSize: Ds.type.body.size }
        renderType: Text.NativeRendering
        selectByMouse: true
        clip: true
        focus: true
        Accessible.role: Accessible.EditableText
        Accessible.name: "Rechercher"

        Keys.onUpPressed: root.moveSelection(-1)
        Keys.onDownPressed: root.moveSelection(1)
        Keys.onReturnPressed: root.accepted()
        Keys.onEscapePressed: root.escapePressed()
        Keys.onPressed: (e) => {
            if (e.key === Qt.Key_Menu || (e.key === Qt.Key_F10 && (e.modifiers & Qt.ShiftModifier))) {
                root.menuRequested()
                e.accepted = true
            }
        }
    }
    Text {
        anchors.left: input.left
        anchors.verticalCenter: parent.verticalCenter
        visible: input.text.length === 0
        text: "Rechercher…"
        color: Ds.color.text.tertiary
        font: input.font
        renderType: Text.NativeRendering
    }
    Text {
        id: commands
        anchors.right: parent.right; anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        visible: input.text.length === 0
        text: "› Commandes"
        color: commandsHover.hovered ? Ds.color.text.primary : Ds.color.text.secondary
        font { family: "Inter"; pixelSize: Ds.type.description.size }
        renderType: Text.NativeRendering
        HoverHandler { id: commandsHover }
        TapHandler { onTapped: { input.text = ">"; input.forceActiveFocus() } }
        Accessible.role: Accessible.Button
        Accessible.name: "Commandes"
    }
}
