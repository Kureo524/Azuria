import QtQuick

// Résultat : icône, nom, description juste dessous, trois points alignés à droite. Pas de colonne de type.
Slot {
    id: root
    property var item: ({})
    property bool actionsOut: false     // ses trois points sont partis former le satellite
    source: actionsOut
    readonly property alias dots: more
    readonly property alias titleItem: title
    readonly property alias descriptionItem: description
    readonly property alias iconItem: icon
    signal actionsRequested()

    height: Theme.control.entryHeight
    Accessible.role: Accessible.ListItem
    Accessible.name: item.name || ""
    Accessible.description: item.description || ""
    Accessible.selectable: true
    Accessible.selected: chosen

    AppIcon {
        id: icon
        x: Theme.layout.slotInset
        anchors.verticalCenter: parent.verticalCenter
        initials: root.item.icon || ""
        tint: root.item.tint || "primary"
    }
    Column {
        id: texts
        x: Theme.textEdge - Theme.layout.panelInset
        width: more.x - x - Theme.space(2)
        anchors.verticalCenter: parent.verticalCenter
        Label { id: title; role: "entryTitle"; width: parent.width; text: root.item.name || ""; elide: /\.\w+$/.test(text) ? Text.ElideMiddle : Text.ElideRight }   // garde l'extension d'un fichier
        Label { id: description; role: "description"; tone: root.chosen ? "secondaryOnSelected" : "secondary"; width: parent.width; text: root.item.description || "" }
    }
    MoreButton {
        id: more
        // Le dernier point tombe sur le bord droit du contenu, comme la fin du filet.
        x: parent.width - Theme.layout.slotInset - (width + drawnWidth) / 2
        anchors.verticalCenter: parent.verticalCenter
        label: root.item.name || ""
        strong: root.chosen || root.hovered
        opacity: root.actionsOut ? 0 : 1
        onTapped: root.actionsRequested()
    }
}
