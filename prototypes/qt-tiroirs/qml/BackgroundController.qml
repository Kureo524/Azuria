import QtQuick

// Fond d'écran d'un écran. Au repos, c'est Windows qui l'affiche (on lui donne la même image, pour tous les bureaux
// virtuels) : le changement de bureau (Ctrl+Win+flèche) montre déjà le bon fond, et rien ne reste en mémoire.
//
// Pour un changement de fond, une fenêtre transparente est créée derrière les icônes (WorkerW), le nouveau fond y
// arrive en fondu au-dessus de celui de Windows qui transparaît, puis Windows le reçoit et la fenêtre est détruite.
// Une fenêtre neuve à chaque fois : masquée puis remontrée, Qt la replaçait à sa façon (sur le mauvais écran), et
// gardée réduite, elle coûtait ~12 Mo (son périphérique graphique).
QtObject {
    id: ctl

    property var targetScreen
    property string source            // fond voulu (URL file:///)
    property string current           // fond affiché par Windows
    property bool fadeDone: true
    property bool systemDone: true
    property var win: null

    // Taille physique de l'écran, lue chez Windows (pas déduite des coordonnées logiques de Qt).
    readonly property size pixelSize: Native.screenPixelSize(targetScreen)

    function trace(msg) { console.log("[fond " + targetScreen.name + "]", msg, "| fondu fini:", fadeDone, "posé:", systemDone) }

    onSourceChanged: {
        if (source === "")
            return
        if (current === "") {           // démarrage : Windows a déjà (ou reçoit) ce fond, rien à montrer
            current = source
            return
        }
        if (source === current && fadeDone)
            return
        trace("changement → " + source.split("/").pop())
        hideDelay.stop()
        fadeDone = false
        systemDone = false
        if (!win)
            win = windowComponent.createObject(null, { targetScreen: targetScreen })
        win.restart()
        WallpaperCache.prepare(source, pixelSize.width, pixelSize.height)
    }

    property Connections cacheWatch: Connections {
        target: WallpaperCache
        function onPrepared(src, w, h, ktxUrl, encodeMs) {
            if (!ctl.win || src !== ctl.source || w !== ctl.pixelSize.width || h !== ctl.pixelSize.height
                    || ktxUrl === "" || ctl.fadeDone)
                return
            ctl.trace("prêt en " + encodeMs + " ms")
            ctl.win.show(ktxUrl)
        }
    }

    property Connections systemWatch: Connections {
        target: Native
        function onSystemWallpaperApplied(url) {
            if (url === ctl.source && !ctl.systemDone) {
                ctl.systemDone = true
                ctl.trace("Windows a le fond")
                ctl.maybeRelease()
            }
        }
    }

    function fadeFinished() {
        current = source
        fadeDone = true
        trace("fondu terminé")
        // Windows reçoit le fond (notre fenêtre le couvre pendant qu'il le pose), sauf si un autre écran l'a déjà fait.
        if (systemDone)
            maybeRelease()
        else
            Native.setSystemWallpaper(source)
    }

    // Le dernier des deux (fondu fini, fond posé chez Windows) déclenche la destruction de la fenêtre, avec un délai :
    // l'Explorateur repeint son fond un peu après la fin de l'appel.
    function maybeRelease() {
        if (fadeDone && systemDone && win)
            hideDelay.restart()
    }
    property Timer hideDelay: Timer {
        interval: 800
        onTriggered: {
            if (!ctl.fadeDone || !ctl.systemDone || !ctl.win)
                return
            ctl.trace("au repos")
            ctl.win.destroy()
            ctl.win = null
        }
    }

    property Component windowComponent: Component {
        Window {
            id: w
            property var targetScreen
            screen: targetScreen
            flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
            color: "transparent"
            title: "fond " + targetScreen.name
            width: 1
            height: 1
            visible: true

            // Nouveau changement : repart de zéro (calque vide), fenêtre plein écran derrière les icônes.
            function restart() {
                fade.stop()
                layer.file = ""
                layer.opacity = 0.001     // une opacité nulle empêche Qt de synchroniser la texture : jamais prête
                Native.attachToDesktop(w, targetScreen, true)
            }
            function show(ktxUrl) { layer.file = ktxUrl }

            WallpaperLayer {
                id: layer
                anchors.fill: parent
                opacity: 0.001
                onReadyChanged: if (ready) fade.start()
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
                onFinished: ctl.fadeFinished()
            }
        }
    }
}
