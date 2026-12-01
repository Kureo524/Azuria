import QtQuick
import QtQuick.Shapes

// Cadre d'un écran + un tiroir qui sort du bord haut. Une seule forme (cadre et tiroir d'un seul tenant, congés
// concaves) recalculée pendant l'animation. La fenêtre est transparente hors de la forme, et sa région ne garde
// que le cadre et le tiroir : ailleurs, les clics vont aux fenêtres de dessous.
Window {
    id: win

    property var targetScreen
    property string wallpaperName
    signal nextWallpaperRequested()
    signal quitRequested()

    screen: targetScreen
    x: targetScreen.virtualX
    y: targetScreen.virtualY
    width: targetScreen.width
    height: targetScreen.height
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    visible: false   // montrée après le partage du périphérique D3D11 (Component.onCompleted)

    // Jetons (docs/da.md) : cadre 10 / 25, coins de tiroir extraLarge 28.
    readonly property real frame: 10
    readonly property real frameRadius: 25
    readonly property real drawerRadius: 28
    // --contraste : cadre clair, pour juger la forme sur des fenêtres sombres.
    readonly property bool contrast: Qt.application.arguments.indexOf("--contraste") >= 0
    readonly property color surface: contrast ? "#8a7fae" : "#1d1b20"
    readonly property color surfaceContainer: "#2b2930"
    readonly property color surfaceText: "#e6e0e9"
    readonly property color surfaceText2: "#cac4d0"
    readonly property color primary: "#d0bcff"
    readonly property color primaryText: "#381e72"

    // Courbe M3 « emphasized » et durées.
    readonly property var emphasized: [0.05, 0, 0.133333, 0.06, 0.166666, 0.4, 0.208333, 0.82, 0.25, 1, 1, 1]
    readonly property var emphasizedAccelerate: [0.3, 0, 0.8, 0.15, 1, 1]

    // Tiroir du haut.
    readonly property real drawerWidth: 620
    readonly property real drawerHeight: 260
    readonly property real drawerX: (width - drawerWidth) / 2
    property bool open: false
    property real openness: 0          // 0 = rangé, 1 = sorti
    readonly property real drawerShown: openness * drawerHeight

    Behavior on openness {
        NumberAnimation {
            duration: win.open ? 500 : 350
            easing.type: Easing.BezierSpline
            easing.bezierCurve: win.open ? win.emphasized : win.emphasizedAccelerate
        }
    }

    onOpenChanged: {
        openness = open ? 1 : 0
        if (open)
            updateShape()        // la zone cliquable prend tout de suite la taille finale
    }
    onOpennessChanged: if (!open && openness === 0) updateShape()

    function updateShape() {
        // La région coupe aussi le rendu : elle englobe les congés concaves, de part et d'autre du tiroir.
        const drawers = open ? [{ x: drawerX - frameRadius, y: frame, width: drawerWidth + 2 * frameRadius,
                                  height: drawerHeight, radius: drawerRadius }] : []
        Native.setInputShape(win, frame, frameRadius, drawers)
    }

    // Chemin SVG : rectangle de l'écran, moins le trou intérieur ; le trou a une encoche là où le tiroir
    // descend. Remplissage pair-impair : il reste le cadre et le tiroir, d'un seul tenant.
    function framePath(w, h, t, R, xl, dw, dh, r) {
        const xr = xl + dw
        const yt = t
        const e = Math.max(0, dh)
        const f = Math.min(R, e / 2)          // congé concave cadre ↔ tiroir
        const rr = Math.min(r, e / 2, dw / 2) // coins du tiroir
        let p = `M0 0 H${w} V${h} H0 Z `
        p += `M${t + R} ${yt} `
        if (e > 0.5) {
            p += `L${xl - f} ${yt} A${f} ${f} 0 0 1 ${xl} ${yt + f} `
            p += `L${xl} ${yt + e - rr} A${rr} ${rr} 0 0 0 ${xl + rr} ${yt + e} `
            p += `L${xr - rr} ${yt + e} A${rr} ${rr} 0 0 0 ${xr} ${yt + e - rr} `
            p += `L${xr} ${yt + f} A${f} ${f} 0 0 1 ${xr + f} ${yt} `
        }
        p += `L${w - t - R} ${yt} A${R} ${R} 0 0 1 ${w - t} ${yt + R} `
        p += `L${w - t} ${h - t - R} A${R} ${R} 0 0 1 ${w - t - R} ${h - t} `
        p += `L${t + R} ${h - t} A${R} ${R} 0 0 1 ${t} ${h - t - R} `
        p += `L${t} ${yt + R} A${R} ${R} 0 0 1 ${t + R} ${yt} Z`
        return p
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: win.surface
            strokeWidth: -1
            fillRule: ShapePath.OddEvenFill
            PathSvg {
                path: win.framePath(win.width, win.height, win.frame, win.frameRadius,
                                    win.drawerX, win.drawerWidth, win.drawerShown, win.drawerRadius)
            }
        }
    }

    // Contenu du tiroir : il glisse avec le bord du tiroir (ancré en bas) et apparaît une fois la forme
    // bien sortie.
    Item {
        id: drawer
        x: win.drawerX
        y: win.frame
        width: win.drawerWidth
        height: win.drawerShown
        clip: true
        visible: win.openness > 0

        HoverHandler { id: drawerHover }

        Column {
            anchors.bottom: parent.bottom
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottomMargin: 20
            width: parent.width - 40
            spacing: 12
            opacity: Math.max(0, (win.openness - 0.6) / 0.4)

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
                text: "Écran " + win.targetScreen.name + " · " + win.width + "×" + win.height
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

    // Déclencheur : le bord haut du cadre, face au tiroir. Aucun minuteur de sondage : c'est la fenêtre qui
    // reçoit le survol, puisque le cadre fait partie de sa région.
    Item {
        x: win.drawerX
        y: 0
        width: win.drawerWidth
        height: win.frame
        HoverHandler { id: edgeHover }
    }

    Timer {
        id: openDelay
        interval: 120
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

    Component.onCompleted: {
        Native.shareGraphicsDevice(win)
        win.visible = true
        Qt.callLater(afterShown)
    }
    function afterShown() {
        Native.prepareOverlay(win)
        Native.watchFrames(win)
        updateShape()
    }
}
