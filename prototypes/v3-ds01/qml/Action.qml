import QtQuick

// Action d'un menu. Une action sensible garde la même forme : seule sa teinte change, et un filet la sépare.
Slot {
    id: root
    property string icon: "open"
    property string text: ""
    property bool danger: false
    readonly property alias labelItem: label

    height: Theme.control.actionHeight
    Accessible.role: Accessible.MenuItem
    Accessible.name: text
    Accessible.onPressAction: root.tapped()

    Glyph {
        id: glyph
        x: Theme.layout.slotInset + (Theme.control.entryIcon - width) / 2 - Theme.space(2)
        anchors.verticalCenter: parent.verticalCenter
        name: root.icon
        size: Theme.control.actionIcon
        color: root.danger ? Theme.color.semantic.danger : Theme.color.text.secondary
    }
    Label {
        id: label
        x: glyph.x + glyph.width + Theme.control.iconTextGap
        width: parent.width - x - Theme.layout.slotInset
        anchors.verticalCenter: parent.verticalCenter
        text: root.text
        color: root.danger ? Theme.color.semantic.danger : Theme.color.text.primary
    }
}
