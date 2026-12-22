import QtQuick

// Emplacement d'icône d'application. Les initiales sont provisoires : le produit prendra l'icône officielle installée.
Rectangle {
    property string initials: ""
    property string tint: "primary"
    width: Theme.control.entryIcon
    height: width
    radius: Theme.radius.control
    // Un voile clair plutôt qu'une couleur : la tuile se détache au repos, au survol et en sélection.
    color: Qt.alpha(Theme.color.text.primary, Theme.role.iconTileOpacity)

    Text {
        anchors.centerIn: parent
        text: parent.initials
        color: Theme.color.accent[parent.tint]
        font { family: Theme.type.family; pixelSize: Theme.type.secondary.size; weight: Font.Medium }
        renderType: Text.NativeRendering
    }
}
