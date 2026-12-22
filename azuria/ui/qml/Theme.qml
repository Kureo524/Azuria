pragma Singleton
import QtQuick
import Azuria

// Seule porte vers les jetons (ui/tokens.json, lus et validés par le cœur, servis par DesignSystem). Aucun composant
// n'écrit de couleur, de rayon, d'espacement ni de durée en dur. Les règles de la charte (contrastes, grille, cibles)
// sont vérifiées en Rust (azuria-core, tokens.rs), pas ici.
QtObject {
    readonly property var t: DesignSystem.tokens ? JSON.parse(DesignSystem.tokens) : ({})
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

    // Police de la charte, livrée dans l'exécutable (SIL OFL 1.1, voir LICENCES.md).
    readonly property FontLoader regular: FontLoader { source: "fonts/Inter-Regular.ttf" }
    readonly property FontLoader medium: FontLoader { source: "fonts/Inter-Medium.ttf" }
    readonly property bool fontsReady: regular.status === FontLoader.Ready && medium.status === FontLoader.Ready
}
