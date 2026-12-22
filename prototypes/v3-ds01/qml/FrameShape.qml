import QtQuick
import QtQuick.Shapes

// Cadre et launcher : un seul tracé, donc aucune couture possible. Le contour intérieur du cadre monte autour du
// panneau par deux congés concaves.
//
// Les courbes ne sont pas des quarts de cercle : leur courbure part de presque zéro (raccord doux, sans cassure visible
// entre la droite et l'arc). Pour un rayon r : étendue 1,28 r, poignées à 75 %, même flèche au milieu que le cercle.
Shape {
    id: root
    property real panelWidth: Theme.layout.launcherWidth
    property real panelHeight: 0
    property bool resting: true         // au repos, les bords droits tombent sur des pixels entiers
    readonly property real t: Theme.snap(Theme.frame.thickness)
    readonly property real ext: 1.28
    readonly property real bend: 0.75

    readonly property real c: Theme.radius.window * ext                        // coins intérieurs du cadre
    readonly property real h: Math.max(0, resting ? Theme.snap(panelHeight) : panelHeight)
    // Un panneau qui sort à peine du cadre a des courbes plus petites : elles se partagent la hauteur disponible.
    readonly property real share: Math.min(1, h / ((Theme.radius.fillet + Theme.radius.panel) * ext))
    readonly property real f: Theme.radius.fillet * ext * share
    readonly property real p: Theme.radius.panel * ext * share
    readonly property real panelLeft: Theme.snap((width - panelWidth) / 2)
    readonly property real panelRight: panelLeft + panelWidth
    readonly property real panelFloor: height - t
    readonly property real panelTop: panelFloor - h

    // Pas CurveRenderer : il couvre un pixel de trop le long des droites voisines d'une courbe (marche visible à 300 %).
    // Ici les droites sont calées sur les pixels, et l'anticrénelage matériel de la fenêtre adoucit les courbes.
    preferredRendererType: Shape.GeometryRenderer

    ShapePath {
        fillColor: Theme.role.frame
        strokeColor: "transparent"
        fillRule: ShapePath.OddEvenFill
        PathSvg {
            path: {
                const r = root, k = r.bend, W = r.width, H = r.height, t = r.t
                // Coin de (x, y) : on arrive par (ax, ay), on repart par (bx, by), en unités de direction.
                const corner = (x, y, ax, ay, bx, by, e) =>
                    ` L ${x - ax * e} ${y - ay * e} C ${x - ax * e * (1 - k)} ${y - ay * e * (1 - k)}`
                    + ` ${x + bx * e * (1 - k)} ${y + by * e * (1 - k)} ${x + bx * e} ${y + by * e}`
                // Le bord extérieur déborde de l'écran : son anticrénelage y laissait voir un liseré du fond à 125 % et plus.
                let d = `M -4 -4 L ${W + 4} -4 L ${W + 4} ${H + 4} L -4 ${H + 4} Z`
                d += ` M ${t + r.c} ${t}`
                d += corner(W - t, t, 1, 0, 0, 1, r.c)
                d += corner(W - t, r.panelFloor, 0, 1, -1, 0, r.c)
                if (r.h > 0.01) {
                    d += corner(r.panelRight, r.panelFloor, -1, 0, 0, -1, r.f)
                    d += corner(r.panelRight, r.panelTop, 0, -1, -1, 0, r.p)
                    d += corner(r.panelLeft, r.panelTop, -1, 0, 0, 1, r.p)
                    d += corner(r.panelLeft, r.panelFloor, 0, 1, -1, 0, r.f)
                }
                d += corner(t, r.panelFloor, -1, 0, 0, -1, r.c)
                d += corner(t, t, 0, -1, 1, 0, r.c)
                return d + " Z"
            }
        }
    }
}
