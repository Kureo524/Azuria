import QtQuick

// Fond d'écran d'un écran. Au repos, c'est Windows qui l'affiche (on lui donne la même image) : rien ne reste en
// mémoire, et le changement de bureau virtuel (Ctrl+Win+flèche) montre déjà le bon fond.
//
// Pour un changement de fond, cette fenêtre transparente apparaît derrière les icônes (WorkerW), juste au-dessus du
// fond de Windows qui transparaît : le nouveau fond y arrive en fondu, puis Windows le reçoit, et la fenêtre se
// masque en libérant ses ressources graphiques.
Window {
    id: win

    property var targetScreen
    property string source            // fond voulu (URL file:///)
    property string current           // fond affiché par Windows
    property bool fadeDone: true
    property bool systemDone: true

    screen: targetScreen
    x: targetScreen.virtualX
    y: targetScreen.virtualY
    width: targetScreen.width
    height: targetScreen.height
    flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    title: "fond " + targetScreen.name
    visible: false

    readonly property int pixelWidth: Math.round(width * targetScreen.devicePixelRatio)
    readonly property int pixelHeight: Math.round(height * targetScreen.devicePixelRatio)

    onSourceChanged: {
        if (source === "")
            return
        if (current === "") {           // démarrage : Windows a déjà (ou reçoit) ce fond, rien à montrer
            current = source
            return
        }
        if (source === current)
            return
        trace("changement → " + source.split("/").pop())
        fade.stop()
        hideDelay.stop()
        fadeDone = false
        systemDone = false
        layer.file = ""
        layer.opacity = 0.001           // une opacité nulle empêche Qt de synchroniser la texture : jamais prête
        visible = true
        Qt.callLater(() => Native.attachToDesktop(win))
        WallpaperCache.prepare(source, pixelWidth, pixelHeight)
    }

    Connections {
        target: WallpaperCache
        function onPrepared(src, w, h, ktxUrl, encodeMs) {
            if (src !== win.source || w !== win.pixelWidth || h !== win.pixelHeight || ktxUrl === "" || win.fadeDone)
                return
            console.log("Fond", win.targetScreen.name, "prêt en", encodeMs, "ms")
            win.layer.file = ktxUrl
        }
    }

    Connections {
        target: Native
        function onSystemWallpaperApplied(url) {
            if (url === win.source) {
                win.systemDone = true
                win.trace("Windows a le fond")
                win.maybeHide()
            }
        }
    }

    // Le dernier des deux (fondu fini, fond posé chez Windows) déclenche le masquage, avec un délai : l'Explorateur
    // repeint son fond un peu après la fin de l'appel, et l'ancien réapparaissait un instant.
    function trace(msg) { console.log("[fond " + targetScreen.name + "]", msg, "| fondu fini:", fadeDone, "posé:", systemDone, "visible:", visible) }

    function maybeHide() {
        if (fadeDone && systemDone && visible)
            hideDelay.restart()
    }
    Timer {
        id: hideDelay
        interval: 800
        onTriggered: {
            if (!win.fadeDone || !win.systemDone)
                return
            win.trace("masquée")
            win.visible = false
            layer.file = ""
        }
    }

    property alias layer: layer
    WallpaperLayer {
        id: layer
        anchors.fill: parent
        opacity: 0.001
        onReadyChanged: {
            win.trace("calque prêt: " + ready)
            if (ready) fade.start()
        }
    }

    // effectsSlow (M3 expressive) approché : 600 ms, standard decelerate.
    NumberAnimation {
        id: fade
        target: layer
        property: "opacity"
        from: 0.001
        to: 1
        duration: 600
        easing.type: Easing.BezierSpline
        easing.bezierCurve: [0, 0, 0, 1, 1, 1]
        onFinished: {
            win.current = win.source
            win.fadeDone = true
            win.trace("fondu terminé")
            // Windows reçoit le fond maintenant (notre fenêtre le couvre pendant qu'il le pose), sauf si un autre écran
            // l'a déjà fait ; on se masque quand c'est fait.
            if (win.systemDone)
                win.maybeHide()
            else
                Native.setSystemWallpaper(win.source)
        }
    }

    // Masquée, la fenêtre rend sa chaîne d'échange et son graphe de scène (deux tampons de la taille de l'écran).
    Component.onCompleted: Native.releaseWhenHidden(win)
}
