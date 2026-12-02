import QtQuick
import Azuria.Native

// Interrupteur M3 (52 × 32). La pastille grandit (16 → 24 px) et glisse avec le ressort spatialFast.
Item {
    id: toggle
    property bool checked: false
    signal toggled(bool checked)

    implicitWidth: 52
    implicitHeight: 32

    Rectangle {
        anchors.fill: parent
        radius: height / 2
        color: toggle.checked ? Theme.primary : Theme.surfaceContainerHighest
        border.width: toggle.checked ? 0 : 2
        border.color: Theme.outline
        Behavior on color { ColorAnimation { duration: Tokens.duration.short4 } }
    }

    // La pastille glisse par son centre, entre deux positions fixes (16 et 36 px) : sa position ne dépend pas de
    // sa taille animée, sinon chaque image de l'agrandissement relancerait le glissement, qui finirait après lui.
    // Pas d'état « appuyé » à 28 px (M3) : il grossit à l'enfoncement et l'interrupteur ne bascule qu'au
    // relâchement, d'où un mouvement en deux temps refusé par le propriétaire (2 décembre 2026).
    Rectangle {
        property real size: toggle.checked ? 24 : 16
        property real centerX: toggle.checked ? toggle.width - toggle.height / 2 : toggle.height / 2
        width: size
        height: size
        radius: size / 2
        anchors.verticalCenter: parent.verticalCenter
        x: centerX - size / 2
        color: toggle.checked ? Theme.onPrimary : Theme.outline
        Behavior on centerX { NumberAnimation { duration: Motion.duration("spatialFast"); easing: Motion.spring("spatialFast") } }
        Behavior on size { NumberAnimation { duration: Motion.duration("spatialFast"); easing: Motion.spring("spatialFast") } }
        Behavior on color { ColorAnimation { duration: Tokens.duration.short4 } }
    }

    StateLayer {
        id: area
        radius: height / 2
        tint: toggle.checked ? Theme.primary : Theme.onSurface
        onClicked: {
            toggle.checked = !toggle.checked
            toggle.toggled(toggle.checked)
        }
    }
}
