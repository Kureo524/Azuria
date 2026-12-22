import QtQuick

// Texte d'un rôle du design system. La hauteur de ligne vient du jeton : les blocs tombent sur la grille de 4.
Text {
    property string role: "body"
    property string tone: "primary"
    readonly property var spec: Theme.type[role]

    color: Theme.color.text[tone]
    font { family: Theme.type.family; pixelSize: spec.size; weight: spec.weight }
    height: spec.line
    verticalAlignment: Text.AlignVCenter
    elide: Text.ElideRight
    textFormat: Text.PlainText
    renderType: Text.NativeRendering
}
