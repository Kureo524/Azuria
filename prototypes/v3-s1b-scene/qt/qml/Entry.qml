import QtQuick

// Entrée de résultat (DS-01) : 52 DIP, icône 32, 12 d'écart, deux lignes 14/12, trois points à droite.
// Aucun fond au repos ; fond léger au survol ; sélection clavier visible même hors survol.
Item {
    id: root
    required property int index
    required property string name
    required property string description
    required property string icon
    property bool highlighted: false   // slot d'origine du satellite
    signal dotsClicked(real x, real y)
    signal activated()

    readonly property bool selected: ListView.isCurrentItem
    width: ListView.view ? ListView.view.width : 0
    height: Ds.control.entryHeight

    Accessible.role: Accessible.ListItem
    Accessible.name: name
    Accessible.description: description
    Accessible.selected: selected
    Accessible.selectable: true

    Rectangle {
        anchors.fill: parent
        radius: Ds.radius.control
        color: root.selected || root.highlighted ? Ds.color.state.selected
             : hover.hovered ? Ds.color.state.hover : "transparent"
        Behavior on color { ColorAnimation { duration: Ds.motionMs.hover } }
    }
    // Repère de sélection clavier : un trait de 2 DIP, visible même sans survol.
    Rectangle {
        x: 0; width: 2; height: 20; radius: 1
        anchors.verticalCenter: parent.verticalCenter
        color: Ds.color.state.focus
        opacity: root.selected ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Ds.motionMs.selection } }
    }
    Image {
        id: iconImage
        x: 12
        width: Ds.control.entryIcon; height: Ds.control.entryIcon
        anchors.verticalCenter: parent.verticalCenter
        source: Shell.iconBase + root.icon + ".png"
        sourceSize: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
        smooth: true
        mipmap: true
        Accessible.ignored: true
    }
    Column {
        x: iconImage.x + iconImage.width + Ds.control.iconTextGap
        width: dots.x - x - 8
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2
        Text {
            width: parent.width
            text: root.name
            elide: Text.ElideRight
            color: Ds.color.text.primary
            font { family: "Inter"; pixelSize: Ds.type.entryTitle.size; weight: Font.Medium }
            renderType: Text.NativeRendering
        }
        Text {
            width: parent.width
            text: root.description
            elide: Text.ElideRight
            color: Ds.color.text.secondary
            font { family: "Inter"; pixelSize: Ds.type.description.size }
            renderType: Text.NativeRendering
        }
    }
    Item {
        id: dots
        width: 32; height: 32
        anchors.right: parent.right; anchors.rightMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        opacity: hover.hovered || root.selected ? 1 : 0.6
        Row {
            anchors.centerIn: parent
            spacing: 3
            Repeater {
                model: 3
                Rectangle { width: 3; height: 3; radius: 1.5; color: Ds.color.text.secondary }
            }
        }
        TapHandler {
            onTapped: {
                const p = dots.mapToItem(null, dots.width / 2, dots.height / 2)
                root.dotsClicked(p.x, p.y)
            }
        }
        Accessible.role: Accessible.Button
        Accessible.name: "Actions pour " + root.name
    }
    HoverHandler { id: hover }
    TapHandler {
        onTapped: root.ListView.view.currentIndex = root.index
        onDoubleTapped: root.activated()
    }
}
