import QtQuick

// Action d'un menu. Une action sensible garde la même forme : seule sa teinte change, et un filet la sépare.
Slot {
    id: root
    property string icon: "open"
    property string text: ""
    property bool danger: false
    readonly property color dangerColor: chosen ? Theme.color.semantic.dangerOnSelected : Theme.color.semantic.danger
    readonly property alias labelItem: label

    height: Theme.control.actionHeight
    Accessible.role: Accessible.MenuItem
    Accessible.name: text
    Accessible.onPressAction: root.tapped()

    Glyph {
        id: glyph
        // Axe de l'icône d'en-tête : le menu se lit sur une seule verticale.
        x: Theme.layout.satellitePadding - Theme.space(2) + (Theme.control.entryIcon - width) / 2
        anchors.verticalCenter: parent.verticalCenter
        name: root.icon
        size: Theme.control.actionIcon
        color: root.danger ? root.dangerColor : root.chosen ? Theme.color.text.secondaryOnSelected : Theme.color.text.secondary
    }
    Label {
        id: label
        x: Theme.layout.satellitePadding - Theme.space(2) + Theme.control.entryIcon + Theme.control.iconTextGap
        width: parent.width - x - Theme.layout.slotInset
        anchors.verticalCenter: parent.verticalCenter
        text: root.text
        color: root.danger ? root.dangerColor : Theme.color.text.primary
    }
}
