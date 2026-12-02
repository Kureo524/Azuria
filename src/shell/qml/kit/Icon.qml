import QtQuick
import Azuria.Native

// Icône Material Symbols Rounded (police variable réduite, tools/fonts/icons.txt). `fill` passe de 0 à 1 pour
// l'état actif, en 200 ms (docs/da.md §6).
Text {
    property string name
    property real fill: 0
    property int size: 20
    property int weight: 400

    text: Icons.codepoints[name] ?? ""
    color: Theme.onSurfaceVariant
    font.family: Tokens.font.icons
    font.pixelSize: size
    font.variableAxes: ({ "FILL": fill, "wght": weight, "opsz": Math.min(48, Math.max(20, size)) })
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
    width: size
    height: size

    Behavior on fill {
        NumberAnimation { duration: Tokens.duration.short4; easing.type: Easing.BezierSpline; easing.bezierCurve: Tokens.standard }
    }
}
