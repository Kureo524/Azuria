import QtQuick
import QtQuick.Shapes

// Fond de démonstration dessiné pour l'occasion (ni image tierce, ni fond du produit). Sombre et clair : les surfaces
// doivent rester lisibles sur les deux. Le haut du ciel sombre reste plus clair que le cadre, pour qu'on le juge.
Item {
    id: root
    property bool light: false
    readonly property var c: light
        ? { sky: ["#C9D4DF", "#DDE3E8", "#EFEDE8"], far: "#B3C0CC", mid: "#94A5B4", near: "#75899A", moon: "#FBFAF6", mist: "#E6EBEF" }
        : { sky: ["#2A3644", "#334352", "#57646F"], far: "#37485A", mid: "#30414F", near: "#3A4C5B", moon: "#C9CFD3", mist: "#6B7B89" }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: root.c.sky[0] }
            GradientStop { position: 0.45; color: root.c.sky[1] }
            GradientStop { position: 0.8; color: root.c.sky[2] }
        }
    }
    Rectangle {
        x: root.width * 0.76; y: root.height * 0.15
        width: root.height * 0.095; height: width; radius: width / 2
        color: root.c.moon
    }
    component Ridge: Shape {
        id: ridge
        property var points: []
        property color highColor
        property color lowColor
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"
            fillGradient: LinearGradient {
                x1: 0; y1: ridge.height * 0.3; x2: 0; y2: ridge.height
                GradientStop { position: 0; color: ridge.highColor }
                GradientStop { position: 1; color: ridge.lowColor }
            }
            PathSvg {
                path: {
                    const W = ridge.width, H = ridge.height, p = ridge.points
                    let d = `M 0 ${H} L 0 ${p[0][1] * H}`
                    for (let i = 1; i < p.length; ++i) d += ` L ${p[i][0] * W} ${p[i][1] * H}`
                    return d + ` L ${W} ${H} Z`
                }
            }
        }
    }
    Ridge {
        highColor: root.c.far; lowColor: root.c.mist
        points: [[0, .60], [.06, .55], [.11, .57], [.19, .43], [.23, .47], [.29, .41], [.36, .53], [.44, .46], [.50, .52], [.58, .39], [.64, .45], [.71, .50], [.80, .42], [.88, .51], [.95, .47], [1, .52]]
    }
    Ridge {
        highColor: root.c.mid; lowColor: root.c.mid
        points: [[0, .72], [.08, .64], [.15, .69], [.24, .58], [.31, .66], [.40, .71], [.49, .61], [.57, .68], [.67, .59], [.75, .67], [.84, .62], [.92, .70], [1, .64]]
    }
    Ridge {
        highColor: root.c.near; lowColor: root.c.near
        points: [[0, .80], [.12, .84], [.22, .77], [.35, .86], [.50, .80], [.63, .87], [.78, .79], [.90, .85], [1, .78]]
    }
}
