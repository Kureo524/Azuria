import QtQuick
import QtQuick.Shapes

// Launcher : émerge du bord bas du cadre par des congés concaves (un seul tracé), avec la liste, la recherche et le
// satellite. Le cadre lui-même est dessiné en natif (nativeframe.cpp) ; cette fenêtre reprend la portion de bande
// sous le launcher pour que la jonction soit d'un seul tenant.
Window {
    id: win
    readonly property real t: Ds.frame.thickness
    readonly property real f: 12                       // congé de jonction
    readonly property real r: Ds.radius.panel
    readonly property real panelW: 560
    readonly property real gap: 16
    readonly property real satW: 220
    readonly property real pad: 12
    readonly property real rowH: Ds.control.entryHeight
    readonly property int rows: Math.max(1, Math.min(5, Catalog.count))
    readonly property real listH: rows * rowH + (rows - 1) * 4
    readonly property real panelH: pad + 24 + listH + 8 + 1 + 52 + pad
    readonly property real maxPanelH: pad + 24 + 5 * rowH + 16 + 8 + 1 + 52 + pad

    width: f + panelW + f + gap + satW + 16
    height: maxPanelH + t + 24
    color: "transparent"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool
    title: "Azuria S1-b launcher (Qt Quick)"

    property bool isOpen: false
    property int satIndex: -1
    property var satEntry: ({})
    property real satOriginX: 0
    property real satOriginY: 0

    Spring { id: openSpring; target: win.isOpen ? 1 : 0 }
    Spring { id: heightSpring; target: win.panelH; value: win.panelH; epsilon: 0.05 }
    Spring { id: satSpring; target: win.satIndex >= 0 ? 1 : 0 }

    readonly property real curH: openSpring.value * heightSpring.value
    readonly property real panelTop: height - t - curH

    // --- Actions (clavier, souris, banc) -----------------------------------------------------------------------
    function open() {
        if (!visible) {
            Shell.placeLauncher(win, f + panelW / 2)
            win.show()
        }
        isOpen = true
        updateMask()
        if (!Shell.benchRunning)
            Shell.activate(win)
        search.inputItem.forceActiveFocus()
    }
    function close() {
        satIndex = -1
        isOpen = false
    }
    function keepReadingOrder() { Shell.orderByIndex(list.contentItem) }
    function toggle() { isOpen ? close() : open() }
    function moveSelection(delta) {
        list.currentIndex = Math.max(0, Math.min(list.count - 1, list.currentIndex + delta))
    }
    function openSat(index, x, y) {
        satEntry = Catalog.get(index)
        list.currentIndex = index
        satOriginX = x
        satOriginY = y
        satIndex = index
        updateMask()
    }
    function openSatForCurrent() {
        const item = list.itemAtIndex(list.currentIndex)
        if (!item)
            return
        const p = item.mapToItem(null, item.width - 24, item.height / 2)
        openSat(list.currentIndex, p.x, p.y)
    }
    function closeSat() { satIndex = -1 }
    function handleEscape() { satIndex >= 0 ? closeSat() : close() }

    // Clics : seul ce qui est dessiné capte la souris. Le masque change aux transitions, jamais à chaque image.
    function updateMask() {
        // Hauteur réelle du panneau : on grandit tout de suite, on ne rétrécit qu'à la fin de l'animation (la région
        // découpe aussi le rendu).
        const h = Math.max(panelH, heightSpring.value)
        const rects = [Qt.rect(0, height - t - h, 2 * f + panelW, h + t)]
        if (satIndex >= 0)
            rects.push(Qt.rect(sat.anchorX, sat.centerY - sat.panelH / 2, satW, sat.panelH))
        Shell.setMask(win, rects)
    }

    onActiveChanged: if (!active && isOpen && !Shell.benchRunning) close()
    onPanelHChanged: if (visible) updateMask()
    Connections {
        target: heightSpring
        function onMovingChanged() { if (!heightSpring.moving && win.visible) win.updateMask() }
    }
    Connections {
        target: openSpring
        function onValueChanged() {
            if (!win.isOpen && openSpring.value === 0 && openSpring.velocity === 0) {
                win.hide()
                search.text = ""
            }
        }
    }
    Connections {
        target: satSpring
        function onValueChanged() { if (satSpring.value === 0) win.updateMask() }
    }
    Connections {
        target: Shell
        function onToggleRequested() { win.toggle() }
        function onBenchAction(action) {
            if (action === "open") win.open()
            else if (action === "close") win.close()
            else if (action.startsWith("type:")) search.text += action.slice(5)
            else if (action === "down") win.moveSelection(1)
            else if (action === "sat") win.openSatForCurrent()
            else if (action === "satclose") win.closeSat()
            else if (action === "esc") win.handleEscape()
            else if (action === "clear") search.text = ""
        }
    }

    // --- Forme : bande du cadre + congés concaves + panneau, un seul tracé ----------------------------------------
    Shape {
        id: shape
        width: 2 * win.f + win.panelW
        height: win.height
        visible: win.curH > 0.25
        preferredRendererType: Shape.CurveRenderer
        readonly property real hh: height
        readonly property real fe: Math.min(win.f, win.curH)
        readonly property real re: Math.max(0, Math.min(win.r, win.curH - fe))
        readonly property real topY: win.panelTop
        readonly property real rightX: win.f + win.panelW

        ShapePath {
            fillColor: Shell.translucent ? Qt.alpha(Ds.color.surface.obsidian, Ds.material.translucent.tintOpacity)
                                         : Ds.color.surface.obsidian
            strokeColor: "transparent"
            // En translucide, on ne repasse pas sur la bande opaque du cadre (l'opacité doublerait).
            startX: 0; startY: Shell.translucent ? shape.hh - win.t : shape.hh
            PathLine { x: 0; y: shape.hh - win.t }
            PathLine { x: win.f - shape.fe; y: shape.hh - win.t }
            PathArc { x: win.f; y: shape.hh - win.t - shape.fe; radiusX: shape.fe; radiusY: shape.fe; direction: PathArc.Counterclockwise }
            PathLine { x: win.f; y: shape.topY + shape.re }
            PathArc { x: win.f + shape.re; y: shape.topY; radiusX: shape.re; radiusY: shape.re }
            PathLine { x: shape.rightX - shape.re; y: shape.topY }
            PathArc { x: shape.rightX; y: shape.topY + shape.re; radiusX: shape.re; radiusY: shape.re }
            PathLine { x: shape.rightX; y: shape.hh - win.t - shape.fe }
            PathArc { x: shape.rightX + shape.fe; y: shape.hh - win.t; radiusX: shape.fe; radiusY: shape.fe; direction: PathArc.Counterclockwise }
            PathLine { x: shape.width; y: shape.hh - win.t }
            PathLine { x: shape.width; y: Shell.translucent ? shape.hh - win.t : shape.hh }
        }
    }

    // --- Contenu, découvert à mesure que le panneau monte ------------------------------------------------------
    Item {
        x: win.f; width: win.panelW
        y: win.panelTop; height: win.curH
        clip: true
        Item {
            anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
            height: heightSpring.value
            opacity: Math.min(1, openSpring.value * 1.5)

            Text {
                x: win.pad + 12; y: win.pad + 4
                text: Catalog.errorText || (search.text.length ? "Résultats" : "Favoris")
                color: Catalog.errorText ? Ds.color.semantic.danger : Ds.color.text.secondary
                font { family: "Inter"; pixelSize: Ds.type.secondary.size }
                renderType: Text.NativeRendering
            }
            ListView {
                id: list
                x: win.pad; width: parent.width - 2 * win.pad
                y: win.pad + 24; height: win.listH
                spacing: 4
                clip: true
                model: Catalog
                boundsBehavior: Flickable.StopAtBounds
                highlightMoveDuration: 0
                // Qt retire le ListItem (UI Automation) des lignes préparées hors champ après une insertion ciblée : une
                // ligne de 52 DIP se crée en une image, on ne prépare donc rien d'avance.
                cacheBuffer: 0
                keyNavigationEnabled: false
                Accessible.role: Accessible.List
                Accessible.name: search.text.length ? "Résultats" : "Favoris"
                delegate: Entry {
                    // UI Automation lit les lignes dans leur ordre de création : on le remet dans l'ordre affiché.
                    Component.onCompleted: Qt.callLater(win.keepReadingOrder)
                    onIndexChanged: Qt.callLater(win.keepReadingOrder)
                    highlighted: index === win.satIndex
                    onDotsClicked: (x, y) => win.openSat(index, x, y)
                    onActivated: win.close()
                }
            }
            Rectangle {
                id: separator
                x: win.pad; width: parent.width - 2 * win.pad
                y: list.y + list.height + 8; height: 1
                color: Ds.color.surface.steel
            }
            SearchField {
                id: search
                x: win.pad; width: parent.width - 2 * win.pad
                y: separator.y + 1
                onTextChanged: { Catalog.query = text; list.currentIndex = 0; win.satIndex = -1 }
                onMoveSelection: (d) => win.moveSelection(d)
                onAccepted: win.close()
                onEscapePressed: win.handleEscape()
                onMenuRequested: win.openSatForCurrent()
            }
        }
    }

    Satellite {
        id: sat
        anchors.fill: parent
        progress: satSpring.value
        entry: win.satEntry
        originX: win.satOriginX
        originY: win.satOriginY
        anchorX: 2 * win.f + win.panelW + win.gap
        centerY: Math.max(panelH / 2 + 4, Math.min(win.height - win.t - panelH / 2 - 4, win.satOriginY))
        panelW: win.satW
        onActionTriggered: (action) => {
            if (!action.endsWith("favoris"))
                return win.close()
            Catalog.toggleFavorite(win.satIndex)
            win.closeSat()
        }
    }
}
