import QtQuick

// Fond d'écran dessiné par Azuria, placé derrière les icônes (WorkerW). L'image est préparée hors du fil
// principal par WallpaperCache (recadrée à l'écran, compressée en BC7, mise en cache en KTX), puis affichée en
// fondu par-dessus l'ancienne, libérée ensuite.
Window {
    id: win

    property var targetScreen
    property string source
    property string attachedTo: ""
    property int lastEncodeMs: -1

    screen: targetScreen
    x: targetScreen.virtualX
    y: targetScreen.virtualY
    width: targetScreen.width
    height: targetScreen.height
    flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "#101014"
    visible: false   // montrée après le partage du périphérique D3D11 (Component.onCompleted)

    readonly property int pixelWidth: Math.round(width * targetScreen.devicePixelRatio)
    readonly property int pixelHeight: Math.round(height * targetScreen.devicePixelRatio)

    // Deux calques : « front » est visible, « back » charge la suivante puis passe devant en fondu.
    property Item front: layerA
    property Item back: layerB

    onSourceChanged: if (source !== "" && attachedTo !== "") WallpaperCache.prepare(source, pixelWidth, pixelHeight)

    Connections {
        target: WallpaperCache
        function onPrepared(source, w, h, ktxUrl, encodeMs) {
            if (source !== win.source || w !== win.pixelWidth || h !== win.pixelHeight || ktxUrl === "")
                return
            win.lastEncodeMs = encodeMs
            console.log("Fond prêt en", encodeMs, "ms :", ktxUrl)
            if (win.front.file.toString() === "") {
                win.front.file = ktxUrl
                return
            }
            fade.stop()
            win.back.opacity = 0.001   // une opacité nulle empêche Qt de synchroniser la texture : jamais prête
            win.back.z = 1
            win.front.z = 0
            win.back.file = ktxUrl
        }
    }

    WallpaperLayer {
        id: layerA
        anchors.fill: parent
        onReadyChanged: if (ready && this === win.back) fade.start()
    }

    WallpaperLayer {
        id: layerB
        anchors.fill: parent
        opacity: 0
        onReadyChanged: if (ready && this === win.back) fade.start()
    }

    // effectsSlow (M3 expressive) approché : 600 ms, standard decelerate.
    NumberAnimation {
        id: fade
        target: win.back
        property: "opacity"
        from: 0
        to: 1
        duration: 600
        easing.type: Easing.BezierSpline
        easing.bezierCurve: [0, 0, 0, 1, 1, 1]
        onFinished: {
            const old = win.front
            win.front = win.back
            win.back = old
            old.file = ""   // libère la texture précédente
            old.opacity = 0
        }
    }

    Component.onCompleted: {
        Native.shareGraphicsDevice(win)
        // Pas de fenêtre opaque ici : sans DirectComposition, l'enfant de Progman passe devant les icônes
        // et la barre des tâches (essai du 1er déc. 2026), pour aucun gain de mémoire.
        win.visible = true
        Qt.callLater(afterShown)
    }
    function afterShown() {
        win.attachedTo = Native.attachToDesktop(win)
        console.log("Fond", targetScreen.name, "→", win.attachedTo === "" ? "ÉCHEC du rattachement" : win.attachedTo)
        if (source !== "")
            WallpaperCache.prepare(source, pixelWidth, pixelHeight)
    }
}
