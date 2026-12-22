import QtQuick

// Infobulle demandée par un élément : après un court délai au survol ou à la sélection clavier, la couche d'infobulles
// de la fenêtre (HintLayer, propriété `hints` de la fenêtre) l'affiche au-dessus de tout, hors des zones découpées.
QtObject {
    id: root
    property Item target: null
    property string text: ""
    property bool show: false
    property bool below: false          // préférer le dessous de la cible (planche des états)
    readonly property Timer delay: Timer { interval: 600; onTriggered: root.publish(true) }

    function publish(on) {
        const w = root.target ? root.target.Window.window : null
        if (!w || !w.hints) return
        if (on) w.hints.open(root)
        else w.hints.close(root)
    }
    onShowChanged: {
        if (show && Theme.instant) publish(true)
        else if (show) delay.restart()
        else { delay.stop(); publish(false) }
    }
    Component.onDestruction: publish(false)
}
