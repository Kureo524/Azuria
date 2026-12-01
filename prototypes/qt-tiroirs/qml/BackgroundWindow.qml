import QtQuick

// Fond d'écran dessiné par Azuria, placé derrière les icônes (WorkerW). Fondu entre deux images, décodées en
// tâche de fond à la taille de l'écran ; l'ancienne est libérée après le fondu.
Window {
    id: win

    property var targetScreen
    property string source
    property string attachedTo: ""

    screen: targetScreen
    x: targetScreen.virtualX
    y: targetScreen.virtualY
    width: targetScreen.width
    height: targetScreen.height
    flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "#101014"
    visible: false   // montrée après le partage du périphérique D3D11 (Component.onCompleted)

    // Deux calques : « front » est visible, « back » charge la suivante puis passe devant en fondu.
    property Item front: imageA
    property Item back: imageB

    onSourceChanged: {
        if (source === "")
            return
        if (front.source.toString() === "") {
            front.source = source
            return
        }
        back.opacity = 0
        back.z = 1
        front.z = 0
        back.source = source
    }

    Image {
        id: imageA
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: false
        sourceSize: Qt.size(win.width * Screen.devicePixelRatio, win.height * Screen.devicePixelRatio)
        onStatusChanged: if (status === Image.Ready && this === win.back) fade.start()
    }

    Image {
        id: imageB
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: false
        opacity: 0
        sourceSize: Qt.size(win.width * Screen.devicePixelRatio, win.height * Screen.devicePixelRatio)
        onStatusChanged: if (status === Image.Ready && this === win.back) fade.start()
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
            old.source = ""   // libère l'image précédente
            old.opacity = 0
        }
    }

    Component.onCompleted: {
        Native.shareGraphicsDevice(win)
        win.visible = true
        Qt.callLater(afterShown)
    }
    function afterShown() {
        win.attachedTo = Native.attachToDesktop(win)
        console.log("Fond", targetScreen.name, "→", win.attachedTo === "" ? "ÉCHEC du rattachement" : win.attachedTo)
    }
}
