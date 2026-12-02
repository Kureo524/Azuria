import QtQuick
import QtQuick.Shapes

// Tiroir du haut d'un écran, dans une fenêtre à la taille du tiroir (pas plein écran : une fenêtre Qt porte deux
// tampons de sa taille). Le cadre de l'écran est dessiné en dessous par le compositeur (FrameSurface).
//
// Mouvement, d'après la vidéo de référence de Caelestia (60 i/s) : le panneau, déjà à sa taille, descend d'un bloc
// avec son contenu ; il part vite et ralentit (courbe M3 expressive). Rien n'est recalculé pendant l'animation :
// le panneau se déplace dans une fente découpée, les deux congés concaves sont des formes fixes mises à l'échelle.
Window {
    id: win

    property var targetScreen
    property string wallpaperName
    signal nextWallpaperRequested()
    signal quitRequested()

    // Jetons (docs/da.md) : cadre 10 / 25, coins de tiroir extraLarge 28. Tout est aligné sur des pixels physiques
    // entiers : à 125 %, 10 px font 12,5 pixels, et la demi-rangée partagée entre le cadre (compositeur) et le
    // tiroir (Qt) se voyait comme un trait.
    readonly property real dpr: targetScreen.devicePixelRatio
    function snap(v) { return Math.round(v * dpr) / dpr }
    readonly property real frame: snap(10)
    readonly property real frameRadius: snap(25)
    readonly property real drawerRadius: snap(28)
    // --contraste : cadre clair, pour juger la forme sur des fenêtres sombres.
    readonly property bool contrast: Qt.application.arguments.indexOf("--contraste") >= 0
    // --flou : mode « transparence » (docs/da.md §9) : surface à 0,85, flou de Windows dessous.
    readonly property bool blur: Qt.application.arguments.indexOf("--flou") >= 0
    readonly property color surfaceOpaque: contrast ? "#8a7fae" : "#1d1b20"
    readonly property color surface: blur ? Qt.rgba(surfaceOpaque.r, surfaceOpaque.g, surfaceOpaque.b, 0.85) : surfaceOpaque
    readonly property color surfaceText: "#e6e0e9"
    readonly property color surfaceText2: "#cac4d0"
    readonly property color primary: "#d0bcff"
    readonly property color primaryText: "#381e72"

    // Mouvement : le ressort M3 Expressive « spatial default » (raideur 700, amortissement 0,9). Mesuré sur la vidéo
    // de Caelestia à 60 i/s : 20 / 55 / 80 / 93 / 99 % du trajet à 33 / 66 / 100 / 133 / 166 ms, ce que ce ressort
    // donne à quelques points près. Même ressort à l'aller et au retour.
    readonly property var drawerEasing: Native.spring("spatialDefault")
    readonly property int drawerDuration: Native.springDuration("spatialDefault")

    readonly property real drawerWidth: snap(620)
    readonly property real drawerHeight: snap(260)
    readonly property real overshoot: 1.08                   // marge pour le dépassement de l'entrée
    // Position du tiroir dans l'écran (pixels logiques de l'écran), centré.
    readonly property real drawerX: snap((targetScreen.width - drawerWidth) / 2)

    screen: targetScreen
    x: targetScreen.virtualX + drawerX - frameRadius
    y: targetScreen.virtualY
    width: drawerWidth + 2 * frameRadius
    height: frame + Math.ceil(drawerHeight * overshoot)
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    title: "tiroir " + targetScreen.name
    visible: true

    property bool open: false
    property real openness: 0                       // 0 = rangé, 1 = sorti (dépasse un peu 1 à l'entrée)
    readonly property real drawerShown: openness * drawerHeight
    // Rayon effectif des congés : ils se forment pendant les premiers pixels de la sortie.
    readonly property real filletScale: Math.min(1, Math.max(0, drawerShown / (2 * frameRadius)))

    Behavior on openness {
        NumberAnimation {
            duration: win.drawerDuration
            easing: win.drawerEasing
        }
    }

    onOpenChanged: {
        openness = open ? 1 : 0
        if (open)
            updateShape()        // la zone cliquable prend tout de suite la taille finale
    }
    onOpennessChanged: if (!open && openness === 0) updateShape()
    onDrawerShownChanged: if (blur) Native.updateFrameBlur(win, drawerX, drawerWidth, drawerShown, drawerRadius)

    // Rangé : seule la bande du cadre face au tiroir reçoit la souris (déclencheur). Sorti : toute la fenêtre.
    function updateShape() {
        Native.setInputShape(win, open ? [{ x: 0, y: 0, width: width, height: height }]
                                       : [{ x: frameRadius, y: 0, width: drawerWidth, height: frame }])
    }

    // Couture cadre (compositeur) / tiroir (Qt) : une rangée de pixels de la même couleur par-dessus, en mode opaque
    // seulement (en transparent, la superposition se verrait comme un trait plus sombre).
    Rectangle {
        visible: !win.blur && win.drawerShown > 0.5
        x: win.frameRadius * (1 - win.filletScale)
        y: win.frame - 1 / win.dpr
        width: parent.width - 2 * x
        height: 2 / win.dpr
        color: win.surface
    }

    // La fente du tiroir, juste sous le bord intérieur du cadre : tout ce qui en dépasse est coupé.
    Item {
        id: slot
        y: win.frame
        width: parent.width
        height: Math.max(0, win.drawerShown)
        clip: true
        visible: win.drawerShown > 0.5

        // Congés concaves entre le cadre et le panneau : formes fixes, seule leur échelle change.
        Shape {
            width: win.frameRadius
            height: win.frameRadius
            preferredRendererType: Shape.CurveRenderer
            transform: Scale { origin.x: win.frameRadius; origin.y: 0; xScale: win.filletScale; yScale: win.filletScale }
            ShapePath {
                fillColor: win.surface
                strokeWidth: -1
                PathSvg {
                    path: `M0 0 L${win.frameRadius} 0 L${win.frameRadius} ${win.frameRadius} `
                          + `A${win.frameRadius} ${win.frameRadius} 0 0 0 0 0 Z`
                }
            }
        }
        Shape {
            x: win.frameRadius + win.drawerWidth
            width: win.frameRadius
            height: win.frameRadius
            preferredRendererType: Shape.CurveRenderer
            transform: Scale { origin.x: 0; origin.y: 0; xScale: win.filletScale; yScale: win.filletScale }
            ShapePath {
                fillColor: win.surface
                strokeWidth: -1
                PathSvg {
                    path: `M${win.frameRadius} 0 L0 0 L0 ${win.frameRadius} `
                          + `A${win.frameRadius} ${win.frameRadius} 0 0 1 ${win.frameRadius} 0 Z`
                }
            }
        }

        // Le panneau, à sa taille finale, qui glisse d'un bloc. Au dépassement de l'entrée, il s'allonge un peu
        // au lieu de se décoller du cadre.
        Rectangle {
            id: panel
            x: win.frameRadius
            y: Math.min(0, win.drawerShown - win.drawerHeight)
            width: win.drawerWidth
            height: Math.max(win.drawerHeight, win.drawerShown)
            color: win.surface
            bottomLeftRadius: win.drawerRadius
            bottomRightRadius: win.drawerRadius
            antialiasing: true

            HoverHandler { id: drawerHover }

            Column {
                anchors.bottom: parent.bottom
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottomMargin: 20
                width: parent.width - 40
                spacing: 12

                Text {
                    text: "Azuria — banc d'essai Qt (phase 0)"
                    color: win.surfaceText
                    font.pixelSize: 22
                    font.weight: Font.Medium
                }
                Text {
                    text: Native.stats
                    color: win.surfaceText2
                    font.pixelSize: 14
                }
                Text {
                    text: "Écran " + win.targetScreen.name + " · " + win.targetScreen.width + "×" + win.targetScreen.height
                          + " @" + win.targetScreen.devicePixelRatio + " · fond : " + win.wallpaperName
                    color: win.surfaceText2
                    font.pixelSize: 14
                    elide: Text.ElideRight
                    width: parent.width
                }

                Row {
                    spacing: 8
                    Repeater {
                        model: [
                            { label: "Fond suivant", action: () => win.nextWallpaperRequested() },
                            { label: "Quitter", action: () => win.quitRequested() }
                        ]
                        delegate: Rectangle {
                            required property var modelData
                            width: label.implicitWidth + 40
                            height: 40
                            radius: height / 2
                            color: area.containsMouse ? Qt.lighter(win.primary, 1.08) : win.primary
                            Behavior on color { ColorAnimation { duration: 150 } }
                            Text {
                                id: label
                                anchors.centerIn: parent
                                text: modelData.label
                                color: win.primaryText
                                font.pixelSize: 14
                                font.weight: Font.Medium
                            }
                            MouseArea {
                                id: area
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: modelData.action()
                            }
                        }
                    }
                }
            }
        }
    }

    // Déclencheur : la bande du cadre face au tiroir. Aucun minuteur de sondage : seule cette bande est dans la
    // région de la fenêtre quand le tiroir est rangé.
    Item {
        x: win.frameRadius
        width: win.drawerWidth
        height: win.frame
        HoverHandler { id: edgeHover }
    }

    Timer {
        id: openDelay
        interval: 0           // Caelestia : le tiroir part dès que le curseur touche le bord
        onTriggered: if (edgeHover.hovered) win.open = true
    }
    Timer {
        id: closeDelay
        interval: 300
        onTriggered: if (!edgeHover.hovered && !drawerHover.hovered) win.open = false
    }
    Connections {
        target: edgeHover
        function onHoveredChanged() { edgeHover.hovered ? openDelay.restart() : closeDelay.restart() }
    }
    Connections {
        target: drawerHover
        function onHoveredChanged() { if (!drawerHover.hovered) closeDelay.restart() }
    }

    Component.onCompleted: Qt.callLater(() => {
        Native.prepareOverlay(win)
        Native.watchFrames(win)
        updateShape()
        Native.showFrame(win, surfaceOpaque, blur, frame, frameRadius)
        if (blur)
            Native.updateFrameBlur(win, drawerX, drawerWidth, 0, drawerRadius)
    })
}
