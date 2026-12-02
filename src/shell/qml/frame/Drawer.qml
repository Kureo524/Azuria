import QtQuick
import QtQuick.Shapes
import Azuria.Native

// Un tiroir qui sort du cadre d'un écran (docs/da.md §2 et §7, docs/plan-refonte.md phase 2), sur l'un des quatre
// bords. Méthode validée par le banc d'essai (prototypes/qt-tiroirs) :
// - une fenêtre Qt à la taille du tiroir (pas plein écran : une fenêtre Qt porte deux tampons de sa taille) ;
// - le panneau, déjà à sa taille, glisse d'un bloc avec son contenu, dans une fente découpée ; les congés concaves
//   sont des formes fixes mises à l'échelle : rien n'est recalculé pendant l'animation ;
// - mouvement : ressort M3 « spatialDefault », à l'aller comme au retour ;
// - géométrie alignée sur des pixels physiques entiers (sinon la couture cadre / tiroir se voit à 125 %).
//
// Le dessin est fait une fois, pour un tiroir du bord haut (repère « canonique » : `along` le long du bord,
// `across` vers l'intérieur de l'écran), puis tourné vers le bon bord. Le contenu, lui, n'est pas tourné : il est
// posé à l'endroit sur le panneau.
Window {
    id: win

    required property var targetScreen         // élément de Qt.application.screens
    property string name                        // nom pour `azuria shell toggle`
    property string edge: "top"                 // top, bottom, left, right
    property real length: 400                   // le long du bord (pixels logiques)
    property real depth: 240                    // vers l'intérieur de l'écran
    property real align: 0.5                    // position le long du bord : 0 = début, 0,5 = centré, 1 = fin
    property bool hoverOpen: false              // s'ouvre quand le curseur touche la bande du cadre en face
    property bool open: false
    default property alias content: holder.data

    readonly property bool horizontal: edge === "top" || edge === "bottom"
    readonly property real dpr: targetScreen.devicePixelRatio
    function snap(v) { return Math.round(v * dpr) / dpr }

    readonly property real frame: snap(Frames.thickness)
    readonly property real frameRadius: snap(Frames.rounding)
    readonly property real cornerRadius: snap(Tokens.rounding.extraLarge)
    readonly property real screenAlong: horizontal ? targetScreen.width : targetScreen.height
    // Le tiroir et ses congés restent sur la partie droite du cadre, hors de ses coins arrondis.
    readonly property real margin: frame + 2 * frameRadius
    readonly property real drawerLength: snap(Math.max(0, Math.min(length, screenAlong - 2 * margin)))
    readonly property real drawerDepth: snap(depth)
    readonly property real drawerStart: snap(Math.max(margin, Math.min(screenAlong - margin - drawerLength,
                                                                       (screenAlong - drawerLength) * align)))
    // Taille de la fenêtre dans le repère canonique ; 2 % de marge pour le léger dépassement du ressort.
    readonly property real along: drawerLength + 2 * frameRadius
    readonly property real across: frame + Math.ceil(drawerDepth * 1.02 * dpr) / dpr

    // Ouverture : 0 = rangé, 1 = sorti (le ressort dépasse un peu 1).
    property real openness: 0
    readonly property real shown: openness * drawerDepth
    // Les congés se forment pendant les premiers pixels de la sortie.
    readonly property real filletScale: Math.min(1, Math.max(0, shown / (2 * frameRadius)))

    Behavior on openness {
        NumberAnimation { duration: Motion.duration("spatialDefault"); easing: Motion.spring("spatialDefault") }
    }

    // Rectangle du repère canonique → rectangle de la fenêtre.
    function toWindow(x, y, w, h) {
        switch (edge) {
        case "bottom": return Qt.rect(along - x - w, across - y - h, w, h)
        case "left": return Qt.rect(y, along - x - w, h, w)
        case "right": return Qt.rect(across - y - h, x, h, w)
        default: return Qt.rect(x, y, w, h)
        }
    }
    readonly property rect slotRect: toWindow(0, frame - 1 / dpr, along, Math.max(0, shown) + 1 / dpr)
    readonly property rect contentRect: toWindow(frameRadius, frame + shown - drawerDepth, drawerLength, drawerDepth)
    readonly property rect triggerRect: toWindow(frameRadius, 0, drawerLength, frame)

    screen: targetScreen
    width: horizontal ? along : across
    height: horizontal ? across : along
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    title: "Azuria " + name
    // La fenêtre n'est à l'écran que tiroir sorti (ou en mouvement) : masquée, elle rend sa mémoire graphique
    // (~18 Mo par fenêtre, mesuré le 2 décembre 2026). Rangé, c'est un déclencheur natif (FrameService) qui
    // guette le curseur sur la bande du cadre.
    visible: !Frames.suspended && (open || openness > 0)

    onOpenChanged: openness = open ? 1 : 0

    // Zone qui reçoit la souris : le tiroir sorti et la bande du cadre en face, sans la marge du dépassement.
    function updateShape() {
        Frames.setInputShape(win, [toWindow(0, 0, along, frame + drawerDepth)])
    }
    function setup() {
        Frames.prepareDrawer(win, hoverOpen)   // au chaud : les tiroirs du survol s'ouvrent sans délai
        Frames.placeDrawer(win, targetScreen, edge, drawerStart - frameRadius, triggerRect)
        updateShape()
    }
    Component.onCompleted: Qt.callLater(setup)
    onWidthChanged: Qt.callLater(setup)
    onHeightChanged: Qt.callLater(setup)
    onDrawerStartChanged: Qt.callLater(setup)
    Connections {
        target: win.targetScreen
        function onVirtualXChanged() { Qt.callLater(win.setup) }
        function onVirtualYChanged() { Qt.callLater(win.setup) }
    }

    Connections {
        target: Frames
        function onToggleRequested(panel, x, y) {
            if (panel === win.name && x === win.targetScreen.virtualX && y === win.targetScreen.virtualY)
                win.open = !win.open
        }
        function onSuspendedChanged() { if (Frames.suspended) { win.open = false; win.openness = 0 } }
        function onTriggered(window) {
            if (window === win && win.hoverOpen) {
                win.open = true
                closeDelay.restart()   // si le curseur est déjà reparti
            }
        }
    }

    // La fente : juste sous le bord intérieur du cadre (avec une rangée de recouvrement pour la couture). Tout ce
    // qui en dépasse est coupé ; elle est alignée sur les axes, la découpe reste un simple rectangle.
    Item {
        id: slot
        x: win.slotRect.x
        y: win.slotRect.y
        width: win.slotRect.width
        height: win.slotRect.height
        clip: true
        visible: win.shown > 0.5

        // Le dessin, dans le repère canonique, tourné vers le bon bord.
        Item {
            x: -slot.x
            y: -slot.y
            width: win.along
            height: win.across
            transform: [
                Rotation { angle: win.edge === "left" ? -90 : win.edge === "right" ? 90 : win.edge === "bottom" ? 180 : 0
                           origin.x: win.edge === "bottom" ? win.along / 2 : 0
                           origin.y: win.edge === "bottom" ? win.across / 2 : 0 },
                Translate { x: win.edge === "right" ? win.across : 0; y: win.edge === "left" ? win.along : 0 }
            ]

            // Couture cadre (compositeur) / tiroir (Qt) : une rangée de la même couleur, à cheval sur les deux.
            Rectangle {
                x: win.frameRadius * (1 - win.filletScale)
                y: win.frame - 1 / win.dpr
                width: parent.width - 2 * x
                height: 2 / win.dpr
                color: Theme.surface
            }

            // Congés concaves entre le cadre et le panneau : formes fixes, seule leur échelle change.
            Shape {
                y: win.frame
                width: win.frameRadius
                height: win.frameRadius
                preferredRendererType: Shape.CurveRenderer
                transform: Scale { origin.x: win.frameRadius; xScale: win.filletScale; yScale: win.filletScale }
                ShapePath {
                    fillColor: Theme.surface
                    strokeWidth: -1
                    PathSvg {
                        path: `M0 0 L${win.frameRadius} 0 L${win.frameRadius} ${win.frameRadius} `
                              + `A${win.frameRadius} ${win.frameRadius} 0 0 0 0 0 Z`
                    }
                }
            }
            Shape {
                x: win.frameRadius + win.drawerLength
                y: win.frame
                width: win.frameRadius
                height: win.frameRadius
                preferredRendererType: Shape.CurveRenderer
                transform: Scale { xScale: win.filletScale; yScale: win.filletScale }
                ShapePath {
                    fillColor: Theme.surface
                    strokeWidth: -1
                    PathSvg {
                        path: `M${win.frameRadius} 0 L0 0 L0 ${win.frameRadius} `
                              + `A${win.frameRadius} ${win.frameRadius} 0 0 1 ${win.frameRadius} 0 Z`
                    }
                }
            }

            // Le panneau, à sa taille finale, qui glisse d'un bloc. Au dépassement du ressort, il s'allonge un peu
            // au lieu de se décoller du cadre.
            Rectangle {
                x: win.frameRadius
                y: win.frame + Math.min(0, win.shown - win.drawerDepth)
                width: win.drawerLength
                height: Math.max(win.drawerDepth, win.shown)
                color: Theme.surface
                bottomLeftRadius: win.cornerRadius
                bottomRightRadius: win.cornerRadius
                antialiasing: true
            }
        }

        // Le contenu, à l'endroit, posé sur le panneau et glissant avec lui.
        Item {
            id: holder
            x: win.contentRect.x - slot.x
            y: win.contentRect.y - slot.y
            width: win.contentRect.width
            height: win.contentRect.height
        }
    }

    // Survol du tiroir sorti. Le curseur qui revient pendant la fermeture le fait ressortir.
    HoverHandler {
        id: hover
        onHoveredChanged: {
            if (hovered) {
                closeDelay.stop()
                if (win.hoverOpen)
                    win.open = true
            } else if (win.open) {
                closeDelay.restart()
            }
        }
    }
    // Rangé 300 ms après la sortie du curseur : on peut frôler le bord du tiroir sans le refermer. Qt ne voit le
    // curseur qu'après un mouvement dans la fenêtre : tant qu'il n'en a pas vu, on demande à Windows où il est.
    Timer {
        id: closeDelay
        interval: 300
        onTriggered: {
            if (hover.hovered)
                return
            if (Frames.cursorInside(win))
                restart()
            else
                win.open = false
        }
    }
}
