pragma Singleton
import QtQuick

// Seule porte vers les jetons. Aucun composant n'écrit de couleur, de rayon ni de durée en dur.
QtObject {
    readonly property var t: TokenStore.values
    readonly property var color: t.color
    readonly property var role: t.role
    readonly property var stroke: t.stroke
    readonly property var shadow: t.shadow
    readonly property var radius: t.radius
    readonly property var frame: t.frame
    readonly property var type: t.type
    readonly property var control: t.control
    readonly property var layout: t.layout
    readonly property var motion: t.motion
    readonly property var ms: t.motionMs
    property bool still: false      // captures : aucun fondu en cours
    readonly property bool instant: still || t.motion.reduced
    property real dpr: 1            // échelle de l'écran, posée par la fenêtre
    // Aligne une longueur sur les pixels de l'écran : à 125 ou 150 %, un bord droit reste net.
    function snap(v) { return Math.round(v * dpr) / dpr }
    function space(n) { return t.space[n] }

    // Axes verticaux communs au launcher : tout s'aligne dessus, du titre à la recherche.
    readonly property real edge: layout.panelInset + layout.slotInset                 // bord gauche du contenu
    readonly property real iconAxis: edge + control.entryIcon / 2                     // centre des icônes et de la loupe
    readonly property real textEdge: edge + control.entryIcon + control.iconTextGap   // bord gauche des textes

    // Contraste WCAG entre deux couleurs opaques.
    function contrast(a, b) {
        const lum = (c) => {
            const f = (v) => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
            return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        }
        const [x, y] = [lum(Qt.color(a)), lum(Qt.color(b))]
        return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
    }
}
