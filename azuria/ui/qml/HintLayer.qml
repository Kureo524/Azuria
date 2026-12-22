import QtQuick

// Couche des infobulles : une seule à la fois, au-dessus de la cible, ou dessous s'il n'y a pas la place, toujours dans
// l'écran et à l'intérieur du cadre.
Item {
    id: layer
    property var owner: null
    property real inset: 0                      // épaisseur du cadre : l'infobulle ne passe jamais dessous
    property bool allowed: true                 // faux pendant la fermeture du launcher : aucune bulle ne revient
    readonly property bool shown: allowed && owner !== null && owner.text.length > 0 && owner.target !== null
    readonly property string text: shown ? owner.text : ""
    readonly property alias bubble: bubble

    function open(hint) { owner = hint }
    function close(hint) { if (owner === hint) owner = null }

    Floating {
        id: bubble
        visible: layer.shown
        radius: Theme.radius.control
        lift: 1
        width: Math.min(label.implicitWidth, 480) + 2 * Theme.space(3)
        height: label.height + 2 * Theme.space(2)
        readonly property point anchor: layer.shown ? layer.owner.target.mapToItem(layer, layer.owner.target.width / 2, 0) : Qt.point(0, 0)
        readonly property real below: layer.shown ? anchor.y + layer.owner.target.height + Theme.space(1) : 0
        readonly property real gap: layer.inset + Theme.space(2)
        x: Theme.snap(Math.max(gap, Math.min(layer.width - gap - width, anchor.x - width / 2)))
        // Au-dessus de la ligne avec un écart de 4 DIP ; dessous s'il n'y a pas la place, ou si la cible le demande.
        readonly property real above: anchor.y - Theme.space(1) - height
        y: Theme.snap(above >= gap && !(layer.shown && layer.owner.below) ? above : below)

        Label {
            id: label
            x: Theme.space(3); y: Theme.space(2)
            width: Math.min(implicitWidth, 480)
            role: "description"
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeightMode: Text.FixedHeight
            lineHeight: Theme.type.description.line      // 16 DIP par ligne : l'infobulle tombe sur la grille
            height: lineCount * lineHeight
            text: layer.text
        }
    }
}
