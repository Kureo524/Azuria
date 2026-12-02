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

    Rectangle {
        property real size: area.pressed ? 28 : toggle.checked ? 24 : 16
        width: size
        height: size
        radius: size / 2
        anchors.verticalCenter: parent.verticalCenter
        x: toggle.checked ? toggle.width - 4 - size : (toggle.height - size) / 2
        color: toggle.checked ? Theme.onPrimary : Theme.outline
        Behavior on x { NumberAnimation { duration: Motion.duration("spatialFast"); easing: Motion.spring("spatialFast") } }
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
