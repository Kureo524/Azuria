import QtQuick
import QtQuick.Shapes

// Icônes au trait, dessinées pour Azuria sur une grille de 16. Le trait garde la même épaisseur à toutes les tailles.
Item {
    id: root
    property string name: "open"
    property real size: 16
    property color color: Theme.color.text.secondary
    property real weight: 1.4

    readonly property var paths: ({
        search: "M 11.5 6.75 C 11.5 9.37 9.37 11.5 6.75 11.5 C 4.13 11.5 2 9.37 2 6.75 C 2 4.13 4.13 2 6.75 2 C 9.37 2 11.5 4.13 11.5 6.75 M 10.2 10.2 L 14 14",
        open: "M 3.5 12.5 L 12.5 3.5 M 5.5 3.5 L 12.5 3.5 L 12.5 10.5",      // même emprise que les autres icônes du menu
        admin: "M 8 2 L 13 3.9 L 13 7.6 C 13 10.7 10.9 12.9 8 14 C 5.1 12.9 3 10.7 3 7.6 L 3 3.9 Z",
        folder: "M 2.5 5 C 2.5 4.2 3 3.7 3.8 3.7 L 6.2 3.7 L 7.8 5.3 L 12.2 5.3 C 13 5.3 13.5 5.8 13.5 6.6 L 13.5 11 C 13.5 11.8 13 12.3 12.2 12.3 L 3.8 12.3 C 3 12.3 2.5 11.8 2.5 11 Z",
        star: "M 8 2.4 L 9.7 5.9 L 13.5 6.4 L 10.7 9.1 L 11.4 12.9 L 8 11.1 L 4.6 12.9 L 5.3 9.1 L 2.5 6.4 L 6.3 5.9 Z",
        trash: "M 3 4.5 L 13 4.5 M 6.2 4.3 L 6.2 2.9 L 9.8 2.9 L 9.8 4.3 M 4.3 4.5 L 4.9 13 L 11.1 13 L 11.7 4.5",
        clear: "M 4.5 4.5 L 11.5 11.5 M 11.5 4.5 L 4.5 11.5",
        chevron: "M 6.2 4 L 10.2 8 L 6.2 12"
    })

    implicitWidth: size
    implicitHeight: size

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: root.color
            strokeWidth: root.weight * 16 / root.size
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: root.paths[root.name] || "" }
        }
        transform: Scale { xScale: root.size / 16; yScale: root.size / 16 }
    }
}
