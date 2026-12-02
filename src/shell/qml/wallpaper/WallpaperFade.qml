import QtQuick
import Azuria.Native

// Changement de fond d'un écran (docs/plan-refonte.md, phase 3 ; méthode validée par le banc d'essai).
// Au repos, c'est Windows qui affiche le fond : rien ne reste en mémoire. Pour un changement, une fenêtre
// transparente neuve est créée derrière les icônes (WorkerW) ; le nouveau fond (décodé, recadré, compressé en BC7
// hors du fil principal) y arrive en fondu au-dessus de celui de Windows qui transparaît. Windows reçoit ensuite le
// fond, puis la fenêtre est détruite.
QtObject {
    id: ctl

    required property var modelData            // l'écran (élément de Qt.application.screens)
    readonly property var targetScreen: modelData
    readonly property string source: Wallpapers.requested === "" ? "" : "file:///" + Wallpapers.requested.replace(/\\/g, "/")
    property string shown                      // fond affiché (par Windows, ou par notre fenêtre)
    property bool fadeDone: true
    property bool systemDone: true
    property var win: null

    readonly property size pixelSize: Background.screenPixelSize(targetScreen)

    function trace(msg) {
        if (Background.trace)
            console.info("[fond", targetScreen.name + "]", msg, "| fondu fini :", fadeDone, "posé :", systemDone)
    }

    onSourceChanged: {
        // Premier fond connu (démarrage) : Windows l'affiche déjà, rien à montrer.
        if (shown === "") {
            shown = source
            return
        }
        if (source === "" || (source === shown && fadeDone))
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
        target: Wallpapers
        function onApplied(path) {
            if ("file:///" + path.replace(/\\/g, "/") === ctl.source && !ctl.systemDone) {
                ctl.systemDone = true
                ctl.trace("Windows a le fond")
                ctl.maybeRelease()
            }
        }
    }

    // Fondu fini : Windows reçoit le fond (une seule fois pour tous les écrans), notre fenêtre le couvre pendant
    // qu'il le pose.
    function fadeFinished() {
        shown = source
        fadeDone = true
        trace("fondu fini")
        Wallpapers.commit(Wallpapers.requested)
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

    Component.onCompleted: shown = source      // au démarrage, Windows affiche déjà ce fond
    Component.onDestruction: if (win) win.destroy()

    property Component windowComponent: Component {
        Window {
            id: w
            property var targetScreen
            screen: targetScreen
            flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
            color: "transparent"
            title: "Azuria fond"
            width: 1
            height: 1
            visible: true

            // Nouveau changement : repart d'un calque vide, fenêtre plein écran derrière les icônes.
            function restart() {
                fade.stop()
                layer.file = ""
                layer.opacity = 0.001     // une opacité nulle empêche Qt de synchroniser la texture : jamais prête
                Background.attachToDesktop(w, targetScreen)
            }
            function show(ktxUrl) { layer.file = ktxUrl }

            WallpaperLayer {
                id: layer
                anchors.fill: parent
                opacity: 0.001
                onReadyChanged: if (ready) { ctl.trace("texture prête, fondu"); fade.start() }
            }

            // docs/da.md §7 : fondu du fond au ressort effectsSlow (~600 ms).
            NumberAnimation {
                id: fade
                target: layer
                property: "opacity"
                from: 0.001
                to: 1
                duration: Motion.duration("effectsSlow")
                easing: Motion.spring("effectsSlow")
                onFinished: ctl.fadeFinished()
            }
        }
    }
}
