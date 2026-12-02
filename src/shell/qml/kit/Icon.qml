import QtQuick
import Azuria.Native

// Icône Material Symbols Rounded (police variable réduite, tools/fonts/icons.txt). `fill` passe de 0 à 1 pour
// l'état actif, en 200 ms (docs/da.md §6).
//
// Deux pièges mesurés le 2 décembre 2026 :
// - le rendu par défaut de Qt Quick (champ de distance) dessine mal les glyphes pleins de cette police : trous,
//   remplissage partiel. Le rendu natif (DirectWrite) les dessine correctement ;
// - Qt garde une copie de la police pour chaque jeu de valeurs d'axes. Animer FILL en continu la fait grimper
//   sans fin (239 Mo en rendu natif, 1,5 Go en rendu par courbes) : l'axe passe donc par crans de 0,1, soit
//   11 copies au plus (53 Mo stables pour tout le banc d'icônes).
Text {
    property string name
    property real fill: 0
    property int size: 20
    property int weight: 400

    readonly property real fillAxis: Math.round(fill * 10) / 10

    text: Icons.codepoints[name] ?? ""
    color: Theme.onSurfaceVariant
    renderType: Text.NativeRendering
    font.family: Tokens.font.icons
    font.pixelSize: size
    font.variableAxes: ({ "FILL": fillAxis, "wght": weight, "opsz": Math.min(48, Math.max(20, size)) })
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
    width: size
    height: size

    Behavior on fill {
        NumberAnimation { duration: Tokens.duration.short4; easing.type: Easing.BezierSpline; easing.bezierCurve: Tokens.standard }
    }
}
